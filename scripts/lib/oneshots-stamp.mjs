/**
 * ⛔ **What the last one-shot bake made, and whether the disk still holds exactly that.**
 *
 * `scripts/bake-oneshots.mjs` keeps a stamp: the bake binary's SHA-256 and every clip's. The bake
 * is deterministic (each clip a function of its instrument and the binary alone), so a binary and
 * clips that match the stamp to the byte are what this bake would write, and it is skipped.
 * Anything else (no stamp, a rebuilt binary, a clip changed, missing or added) bakes again.
 *
 * Pure, so `scripts/oneshots-stamp.test.mjs` can drive it.
 */

/**
 * The stamp for a bake by `exe` that wrote `clips`.
 *
 * @param {string} exe the bake binary's SHA-256
 * @param {ReadonlyMap<string, string>} clips each clip's file name and SHA-256
 * @returns {{ exe: string, clips: Record<string, string> }}
 */
export function stampOf(exe, clips) {
  return { exe, clips: Object.fromEntries([...clips].sort(([a], [b]) => a.localeCompare(b))) };
}

/**
 * ⛔ Is what is on disk the stamp's bake, to the byte? ⚠ An empty roster is never current: a bake
 * that wrote nothing is not a bake to keep.
 *
 * @param {unknown} stamp the stamp as read back, or `undefined` when there is none
 * @param {string} exe the bake binary's SHA-256 now
 * @param {ReadonlyMap<string, string>} clips each clip on disk now, by name, with its SHA-256
 */
export function isCurrent(stamp, exe, clips) {
  if (typeof stamp !== 'object' || stamp === null) return false;
  const { exe: madeBy, clips: made } = /** @type {{ exe?: unknown, clips?: unknown }} */ (stamp);
  if (madeBy !== exe) return false;
  if (typeof made !== 'object' || made === null || Array.isArray(made)) return false;
  const recorded = Object.entries(made);
  if (recorded.length === 0 || recorded.length !== clips.size) return false;
  return recorded.every(([name, hash]) => clips.get(name) === hash);
}
