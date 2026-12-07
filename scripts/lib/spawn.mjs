/**
 * Running a command, on three operating systems, without either of the two traps.
 *
 * ⚠ **Trap one: `npm` and `npx` are `.cmd` shims on Windows**, and since the
 * CVE-2024-27980 fix Node refuses to spawn a `.bat` or `.cmd` at all without a
 * shell. Naming the extension does not help — it still will not run.
 *
 * ⚠ **Trap two: `shell: true` *with an args array* concatenates the arguments
 * unescaped** (Node deprecated it as DEP0190 for exactly that reason), so
 * `['--', '-D', 'warnings']` arrives as `-- -D warnings` and clippy reads
 * `warnings` as a separate argument. A gate that silently stops enforcing
 * anything is worse than one that fails.
 *
 * So: real executables (`cargo`, `node`) run with **no shell** and a real
 * argument array. Only the Windows shims go through a shell, and then as a
 * single string this module builds itself — quoting spaces, and **refusing**
 * any argument `cmd.exe` would reinterpret (see `shellLine`).
 *
 * ⛔ **One copy, because the second one had already fallen into trap two.**
 * `release-local.mjs` spawned `npm` with `shell: process.platform === 'win32'`
 * and an args array — the exact shape `ci-local.mjs` documented and solved —
 * and survived only because none of its arguments happened to need quoting.
 */

import { spawn, spawnSync } from 'node:child_process';

const NODE_SHIMS = new Set(['npm', 'npx', 'yarn', 'pnpm']);
const needsShell = (command) => process.platform === 'win32' && NODE_SHIMS.has(command);

/**
 * ⛔⛔ **What `cmd.exe` would reinterpret, refused rather than escaped** —
 * CRH18, 2026-09-24.
 *
 * ▶ The quoting escaped `"` as `\"`, which `cmd.exe` does not honour: the
 * quote closed the argument and the rest ran as shell text. `%VAR%` expanded,
 * and an empty argument vanished and let the next one take its place — the bug
 * `release-upload.mjs` already met as *"flag needs an argument: --notes"*.
 *
 * ⚠ **A refusal, because escaping for `cmd.exe` is two escapes, not one:** the
 * shell parses the line, then the `.cmd` shim re-parses `%*`, and the rules
 * differ. Every caller today passes plain words, so a clear error costs nothing
 * and cannot be subtly wrong. `\r` and `\n` are in the list because `cmd.exe`
 * ends the command at either. ⛔ Only on the shell path — `cargo` and `node`
 * receive a real argument array and need none of this.
 */
const REINTERPRETED_BY_CMD = /["%&|<>^\r\n]/;

/** Spaces and apostrophes are quoted, as they always were; nothing else is. */
const quote = (argument) => (/[\s']/.test(argument) ? `"${argument}"` : argument);

/**
 * The single string `cmd.exe` is given for a Windows shim, or a refusal.
 *
 * @param {string} command
 * @param {readonly string[]} args
 * @returns {string}
 */
export function shellLine(command, args) {
  for (const argument of args) {
    if (argument === '') {
      throw new Error(
        `⛔ ${command}: an empty argument cannot pass through cmd.exe — it is dropped, and the ` +
          'next argument takes its place. Pass a file or a non-empty value instead.',
      );
    }
    if (REINTERPRETED_BY_CMD.test(argument)) {
      throw new Error(
        `⛔ ${command}: ${JSON.stringify(argument)} carries a character cmd.exe reinterprets ` +
          '(" % & | < > ^ or a line break). It would not arrive as written, so it is refused ' +
          'rather than run.',
      );
    }
  }
  return [command, ...args].map(quote).join(' ');
}

/**
 * `spawnSync`, through a shell only where Windows insists on one.
 *
 * @param {string} command
 * @param {string[]} args
 * @param {import('node:child_process').SpawnSyncOptions} options
 */
export function launch(command, args, options) {
  if (!needsShell(command)) return spawnSync(command, args, options);
  return spawnSync(shellLine(command, args), { ...options, shell: true });
}

/**
 * ⚠ **`launch`, without waiting** — for a gate run beside another (`ci-local.mjs`' side lane,
 * the owner 2026-11-22). Answers `{ status, output }` when the command ends. `capture` pipes
 * both streams into `output`, printed whole when the gate ends so it never interleaves with the
 * gate beside it; otherwise it inherits the console, as `launch` does.
 *
 * @param {string} command
 * @param {string[]} args
 * @param {{ capture?: boolean } & import('node:child_process').SpawnOptions} [options]
 * @returns {Promise<{ status: number | null, output: string }>}
 */
export function launchAsync(command, args, { capture = false, ...options } = {}) {
  const stdio = capture ? ['ignore', 'pipe', 'pipe'] : 'inherit';
  const child = needsShell(command)
    ? spawn(shellLine(command, args), { ...options, stdio, shell: true })
    : spawn(command, args, { ...options, stdio });
  const chunks = [];
  if (capture) {
    child.stdout?.on('data', (chunk) => chunks.push(chunk));
    child.stderr?.on('data', (chunk) => chunks.push(chunk));
  }
  return new Promise((settle) => {
    child.on('error', (error) => settle({ status: null, output: String(error) }));
    child.on('close', (code) =>
      settle({ status: code, output: Buffer.concat(chunks).toString('utf8') }),
    );
  });
}
