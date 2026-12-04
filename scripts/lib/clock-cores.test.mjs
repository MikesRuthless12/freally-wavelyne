import { spawnSync } from 'node:child_process';

import { describe, expect, it } from 'vitest';

import { clockLaunch } from './clock-cores.mjs';

describe('clockLaunch', () => {
  it('returns the command as given when no mask is set, or off Windows', () => {
    expect(clockLaunch('a.exe', ['--x'], {}, 'win32')).toEqual({
      command: 'a.exe',
      args: ['--x'],
      pinned: undefined,
    });
    expect(clockLaunch('a', ['--x'], { WAVELYNE_CLOCK_AFFINITY: 'FFFF' }, 'linux')).toEqual({
      command: 'a',
      args: ['--x'],
      pinned: undefined,
    });
  });

  it('refuses a mask that is not hex, or no cores at all', () => {
    expect(() => clockLaunch('a', [], { WAVELYNE_CLOCK_AFFINITY: 'P-cores' }, 'win32')).toThrow();
    expect(() => clockLaunch('a', [], { WAVELYNE_CLOCK_AFFINITY: '0' }, 'win32')).toThrow();
  });

  it('refuses an argument Start-Process would mangle', () => {
    expect(() =>
      clockLaunch('a', ['say "hi"'], { WAVELYNE_CLOCK_AFFINITY: 'FFFF' }, 'win32'),
    ).toThrow();
  });

  it('pins the run from inside, then starts it with every argument whole', () => {
    const { command, args, pinned } = clockLaunch(
      "C:\\it's\\bench.exe",
      ['--exact', 'a test', '--'],
      { WAVELYNE_CLOCK_AFFINITY: 'ffff' },
      'win32',
    );
    expect(command).toBe('powershell.exe');
    expect(pinned).toBe('FFFF');
    const script = args.at(-1) ?? '';
    expect(script).toContain('ProcessorAffinity = [IntPtr]0xffff');
    expect(script).toContain("PriorityClass = 'Normal'");
    expect(script).toContain("-FilePath 'C:\\it''s\\bench.exe'");
    expect(script).toContain(`-ArgumentList @('--exact','"a test"','--')`);
    expect(script).toContain('exit $run.ExitCode');
  });

  it.runIf(process.platform === 'win32')(
    "⛔ hands back the run's exit code and output, on the cores asked for",
    () => {
      const comspec = process.env.ComSpec ?? 'cmd.exe';
      for (const code of [0, 5, 101]) {
        const { command, args } = clockLaunch(comspec, ['/c', 'exit', String(code)], {
          WAVELYNE_CLOCK_AFFINITY: '1',
        });
        expect(spawnSync(command, args).status).toBe(code);
      }
      const { command, args } = clockLaunch(
        'powershell.exe',
        ['-NoProfile', '-Command', '[Diagnostics.Process]::GetCurrentProcess().ProcessorAffinity'],
        { WAVELYNE_CLOCK_AFFINITY: '1' },
      );
      const run = spawnSync(command, args, { encoding: 'utf8' });
      expect(run.stdout.trim()).toBe('1');
    },
    30_000,
  );

  it.runIf(process.platform === 'win32')(
    '⛔ returns when its command ends, not when something its command started ends',
    () => {
      // ▶ 676's check, 2026-11-22: the busiest studio's bench ended green and its gate hung ten
      // minutes more. `Start-Process -Wait` waits for every process in the tree, and the MSVC
      // linker had left `vctip.exe` running; last run's 15.9-minute gate was the same wait.
      const comspec = process.env.ComSpec ?? 'cmd.exe';
      const { command, args } = clockLaunch(
        comspec,
        ['/c', 'start', '/b', 'ping', '-n', '20', '127.0.0.1', '&', 'exit', '7'],
        { WAVELYNE_CLOCK_AFFINITY: '1' },
      );
      const started = Date.now();
      // ⚠ No pipes, as `ci-local.mjs` runs a gate: a pipe would wait for the leftover too.
      const run = spawnSync(command, args, { stdio: 'ignore' });
      expect(run.status).toBe(7);
      expect(Date.now() - started).toBeLessThan(10_000);
    },
    60_000,
  );
});
