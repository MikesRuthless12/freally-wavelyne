/**
 * ⛔ **Cargo, or the machine's wrapper around it: `CARGO_WRAPPER`.**
 *
 * ▶ A shared machine runs cargo through a wrapper that waits for a build slot
 * and for memory (the parallel builders' `cargo-gate.ps1`, 2026-11-15). A
 * script that spawns `cargo` itself walks straight past it, which is how a
 * gate's workspace build landed on a machine already full. Set
 * `CARGO_WRAPPER` to the wrapper's path and the scripts that use this run it
 * in cargo's place, with cargo's arguments; unset or blank, plain `cargo`.
 * ⚠ The wrapper's exit code must be cargo's: the caller's verdict is it.
 *
 * How the wrapper is started, by its extension:
 * - `.ps1`: through PowerShell (`powershell.exe` on Windows, `pwsh` elsewhere),
 *   `-NoProfile -ExecutionPolicy Bypass -File`;
 * - `.js`, `.mjs`, `.cjs`: through this Node (and so on every platform, which
 *   is what the tests' fake cargo is);
 * - `.cmd`, `.bat`: through `cmd.exe`, as `spawn.mjs`'s `shellLine` builds the
 *   line (it refuses what `cmd.exe` would reinterpret);
 * - anything else: as an executable, with no shell.
 *
 * ⚠ Deliberately dependency-free, like every gate's plumbing.
 */

import { spawnSync } from 'node:child_process';

import { shellLine } from './spawn.mjs';

/**
 * What to spawn for `cargo <args>`, given the environment.
 *
 * @param {readonly string[]} args cargo's own arguments
 * @param {NodeJS.ProcessEnv} [env]
 * @returns {{ command: string, args: string[], shell: boolean }}
 */
export function cargoCommand(args, env = process.env) {
  const wrapper = env.CARGO_WRAPPER?.trim() ?? '';
  if (wrapper === '') return { command: 'cargo', args: [...args], shell: false };
  if (/\.ps1$/i.test(wrapper)) {
    return {
      command: process.platform === 'win32' ? 'powershell.exe' : 'pwsh',
      args: ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', wrapper, ...args],
      shell: false,
    };
  }
  if (/\.[cm]?js$/i.test(wrapper)) {
    return { command: process.execPath, args: [wrapper, ...args], shell: false };
  }
  if (/\.(cmd|bat)$/i.test(wrapper)) {
    return { command: shellLine(wrapper, [...args]), args: [], shell: true };
  }
  return { command: wrapper, args: [...args], shell: false };
}

/**
 * `spawnSync` of `cargo <args>`, or of the wrapper `CARGO_WRAPPER` names.
 *
 * @param {readonly string[]} args
 * @param {import('node:child_process').SpawnSyncOptions} [options]
 */
export function runCargo(args, options = {}) {
  const { command, args: argv, shell } = cargoCommand(args, options.env ?? process.env);
  return shell
    ? spawnSync(command, { ...options, shell: true })
    : spawnSync(command, argv, options);
}
