/**
 * ⛔⛔ **THE THREE PLUGINS WAVELYNE'S INSTALLER CARRIES** — TASK-361A.
 *
 * ▶ Owner, 2026-10-27/28: Freally MIDI Master, Freally Flipcopy and Freally
 * Takelight stay their own products, ship inside Wavelyne's installer, and are
 * listed in its browser **as stock plugins**, with no Generate or Copy keys.
 *
 * ⚠ **By their CLAP ids**, the one rule `crates/wavelyne-host/src/scan.rs`'s
 * `is_bundled` marks them by — the CLAP is the copy Wavelyne hosts, and the
 * VST3 a scan also finds carries a class id of its own and stays a VST3.
 * `bundled-plugins.lock` names the ids, and `bundled.test.tsx` holds this list
 * to it, so a re-pinned plugin whose id changed is a red test rather than a
 * plugin that quietly stops being marked.
 */

import type { DeviceDescriptor } from '../bindings/DeviceDescriptor';

/** ⚠ In the lock's order: MIDI Master, Flipcopy, Takelight — each with the file it installs as. */
const BUNDLED: readonly (readonly [id: string, file: string])[] = [
  ['com.mikeweaver.freally-midi-master', 'Freally MIDI Master.clap'],
  ['com.freallyproducts.flipcopy', 'Freally Flipcopy.clap'],
  ['com.freallyproducts.takelight', 'Freally Takelight.clap'],
];

export const BUNDLED_CLAP_IDS: readonly string[] = Object.freeze(BUNDLED.map(([id]) => id));

/**
 * Is this one of the three — its CLAP, where Wavelyne's installer puts it?
 *
 * ⛔ **The id AND the place** (review, 2026-10-30: C-9). By id alone, any CLAP
 * on the scan paths that declared Takelight's id was shown as Wavelyne's own
 * stock plugin, and the walkthrough ringed it as Takelight. The installer
 * writes each to the system's CLAP folder under the lock's file name, so only
 * that copy is marked. ⚠ Case-blind, and on any drive, since the system
 * folder can sit on another one.
 */
export function isBundledPlugin(
  descriptor: Pick<DeviceDescriptor, 'format' | 'identity' | 'path'>,
): boolean {
  if (descriptor.format !== 'clap') return false;
  const file = BUNDLED.find(([id]) => id === descriptor.identity.uid)?.[1];
  if (file === undefined) return false;
  // ⛔ **Anchored at the drive** (the review of the fix, 2026-10-30): the scan
  // is recursive and a user's own CLAP folder is writable, so a folder that
  // only ENDS in `Common Files\CLAP` is not the system's. `\\?\` is how Windows
  // spells a long path, and it is the same place.
  const path = descriptor.path
    .replaceAll('\\', '/')
    .toLowerCase()
    .replace(/^\/\/\?\//, '');
  return /^[a-z]:\/program files\/common files\/clap\/(.+)$/.exec(path)?.[1] === file.toLowerCase();
}
