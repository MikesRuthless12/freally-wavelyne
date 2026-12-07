/**
 * ⛔⛔ **WHAT `launch` WILL HAND TO `cmd.exe`, AND WHAT IT REFUSES TO.**
 *
 * ▶ Review, 2026-09-24 (CRH18, latent). On Windows `npm`/`npx` are `.cmd`
 * shims and run through `cmd.exe`, as one string `spawn.mjs` quotes itself.
 * The quoting escaped `"` as `\"` — which `cmd.exe` does not honour, so the
 * quote closed the argument and the rest ran as shell text; `%VAR%` expanded;
 * and an empty argument vanished, taking the next one's place (the bug
 * `release-upload.mjs` already met with `--notes ''`).
 *
 * ⚠ **Refused, not escaped.** Correct `cmd.exe` escaping differs between the
 * shell and the batch file it then runs, and every caller today passes plain
 * words; a clear refusal is safe and cannot be subtly wrong. These tests drive
 * the command-line builder directly, so they mean the same on every OS.
 */

import { describe, expect, it } from 'vitest';

import { launchAsync, shellLine } from './lib/spawn.mjs';

describe('shellLine — the one string cmd.exe is given', () => {
  it("keeps today's callers byte-for-byte (the control)", () => {
    expect(shellLine('npm', ['run', '--silent', 'typecheck'])).toBe('npm run --silent typecheck');
    expect(shellLine('npx', ['playwright', 'test', '--project=e2e'])).toBe(
      'npx playwright test --project=e2e',
    );
    expect(shellLine('npm', ['audit', '--audit-level=high'])).toBe('npm audit --audit-level=high');
    // ⚠ A space is quoted, as it always was.
    expect(shellLine('npm', ['run', 'a b'])).toBe('npm run "a b"');
    expect(
      shellLine('npm', ['run', '--silent', 'tauri', '--', 'build', '--bundles', 'msi,nsis']),
    ).toBe('npm run --silent tauri -- build --bundles msi,nsis');
  });

  it('⛔⛔ refuses a double quote, which cmd.exe would read as the end of the argument', () => {
    expect(() => shellLine('npm', ['run', 'say "hi"'])).toThrow(/cmd\.exe/);
  });

  it('⛔⛔ refuses a percent sign, which cmd.exe would expand', () => {
    expect(() => shellLine('npm', ['run', '%PATH%'])).toThrow(/cmd\.exe/);
  });

  it('⛔ refuses the characters cmd.exe treats as operators', () => {
    for (const bad of ['a&b', 'a|b', 'a<b', 'a>b', 'a^b', 'a\nb']) {
      expect(() => shellLine('npx', [bad]), JSON.stringify(bad)).toThrow(/cmd\.exe/);
    }
  });

  it('⛔⛔ refuses an empty argument, which cmd.exe would drop without a word', () => {
    expect(() => shellLine('npm', ['run', '', 'next'])).toThrow(/empty/i);
  });
});

describe('launchAsync — a gate run beside another', () => {
  it('answers the exit status and, captured, the whole output', async () => {
    const ok = await launchAsync(
      process.execPath,
      ['-e', "process.stdout.write('one'); console.error('two')"],
      { capture: true },
    );
    expect(ok.status).toBe(0);
    expect(ok.output).toContain('one');
    expect(ok.output).toContain('two');
    const red = await launchAsync(process.execPath, ['-e', 'process.exit(3)'], { capture: true });
    expect(red.status).toBe(3);
  });
});
