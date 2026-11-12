/**
 * ⛔ **Which devices carry their files on their faces** — TASK-380D — and the
 * slot a pick fills. ⚠ No React: asserted without mounting anything.
 */
import type { DeviceSampleSlot } from '../../bindings/DeviceSampleSlot';
import type { SamplesAdded } from '../../bindings/SamplesAdded';

/** ⛔ The samplers whose faces carry their files (the drum machine's are its pads'). */
export const SAMPLERS: ReadonlySet<string> = new Set([
  'sampler',
  'multisampler',
  'drum_sampler',
  'granular_player',
]);

/** The first slot a pick fills: the first empty one, else the first. */
export function firstOpen(slots: readonly DeviceSampleSlot[]): number {
  return slots.find((slot) => slot.file === null)?.slot ?? 0;
}

/**
 * ⛔ **_Add samples…_'s answer, as the faces take every other** (R4-5, M3's
 * closeout): the slots as they now stand, and — when more files were picked
 * than the device has slots for — the backend's sentence saying how many were
 * left off, shown where a refusal is. ⚠ Only the files that fit were read.
 */
export async function picked(
  asked: Promise<{ readonly value?: SamplesAdded; readonly error?: string }>,
): Promise<{ readonly value?: DeviceSampleSlot[]; readonly error?: string }> {
  const { value, error } = await asked;
  if (value === undefined) return error === undefined ? {} : { error };
  return value.note === null ? { value: value.slots } : { value: value.slots, error: value.note };
}
