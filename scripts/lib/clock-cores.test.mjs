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
});
