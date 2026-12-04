/**
 * ⛔⛔ **A CLOCK READ ON THE CORES ITS LINE WAS SET ON** (review of M12–M14's gates, 2026-11-15).
 *
 * ▶ Why it exists: on the owner's machine every heavy run goes on the efficiency cores at
 * below-normal priority (`half-cpu.cmd`, his rule of 2026-11-03), and a child inherits that. The
 * budgets the devices are held to (TASK-636, TASK-655, TASK-675, TASK-424) were set on the
 * performance cores, where a producer's audio thread runs, and a bench read on the efficiency
 * cores is 1.5–2× slow (the Saturator's 56.95 % read 106 %): the clock-reading gates went red
 * for the cores, never for the code.
 *
 * `WAVELYNE_CLOCK_AFFINITY` — a hex mask (`FFFF`, the performance cores' threads 0–15), set by
 * that wrapper beside `CARGO_BUILD_JOBS` — runs a clock-reading binary, the ones already run
 * alone after the lanes, on those cores at normal priority. ⚠ Unset (every other machine, CI,
 * the Linux container) the command is returned as it came.
 *
 * ⚠ **Pinned from inside, never by `start /affinity`.** A child of a process held to the
 * efficiency cores cannot be started outside them by `start` (it keeps the parent's mask), but a
 * process may move itself: a PowerShell wrapper sets its own mask and priority first, then starts
 * the binary, which inherits both from its first instruction. `Start-Process -NoNewWindow` hands
 * it the wrapper's own pipes, so the output arrives as the binary wrote it, and its exit code is
 * the wrapper's.
 */

const MASK = /^[0-9A-Fa-f]{1,16}$/;

/** A PowerShell single-quoted string: nothing inside is expanded. */
const literal = (text) => `'${text.replaceAll("'", "''")}'`;

/**
 * One argument as `Start-Process` must be handed it: it joins its list with spaces and quotes
 * nothing, so a spaced argument is quoted here, and a `"` (which would need the C runtime's
 * escaping) is refused rather than sent mangled.
 *
 * @param {string} argument
 */
function word(argument) {
  if (argument.includes('"')) {
    throw new Error(`⛔ a clock-pinned argument cannot carry a double quote: ${argument}`);
  }
  return /\s/.test(argument) || argument === '' ? `"${argument}"` : argument;
}

/**
 * `command args`, pinned to `WAVELYNE_CLOCK_AFFINITY`'s cores at normal priority when it is set
 * on Windows; otherwise as given.
 *
 * @param {string} command
 * @param {string[]} args
 * @param {NodeJS.ProcessEnv} [env]
 * @param {NodeJS.Platform} [platform]
 * @returns {{ command: string, args: string[], pinned: string | undefined }}
 */
export function clockLaunch(command, args, env = process.env, platform = process.platform) {
  const mask = env.WAVELYNE_CLOCK_AFFINITY;
  if (platform !== 'win32' || mask === undefined || mask === '') {
    return { command, args, pinned: undefined };
  }
  if (!MASK.test(mask) || /^0+$/.test(mask)) {
    throw new Error(`⛔ WAVELYNE_CLOCK_AFFINITY=${mask} is not a non-zero hex mask (e.g. FFFF)`);
  }
  const list =
    args.length > 0 ? ` -ArgumentList @(${args.map((a) => literal(word(a))).join(',')})` : '';
  const script = [
    '$me = [Diagnostics.Process]::GetCurrentProcess()',
    `$me.ProcessorAffinity = [IntPtr]0x${mask}`,
    "$me.PriorityClass = 'Normal'",
    // ⛔ 676's check (2026-11-22): `-Wait` waits for every process in the tree, and a linker's
    // `vctip.exe` left running held a green gate for ten minutes more. So the command itself is
    // waited for, and nothing it started. ⚠ Its handle is read first, or PowerShell forgets the
    // exit code of a process started without `-Wait`.
    `$run = Start-Process -FilePath ${literal(command)}${list} -NoNewWindow -PassThru`,
    '$null = $run.Handle',
    '$run.WaitForExit()',
    'exit $run.ExitCode',
  ].join('; ');
  return {
    command: 'powershell.exe',
    args: ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', script],
    pinned: mask.toUpperCase(),
  };
}
