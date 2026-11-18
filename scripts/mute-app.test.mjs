import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import { MUTE_SCRIPT, muteCommand, parseMuteLine } from './lib/mute-app.mjs';

describe('the mute helper’s lines', () => {
  it('reads each kind it prints', () => {
    expect(parseMuteLine('READY')).toEqual({ kind: 'ready' });
    expect(parseMuteLine('MUTED 4120 {0.0.0.00000000}.{abc}|\\Device\\x|1%b#\r')).toEqual({
      kind: 'muted',
      pid: 4120,
      id: '{0.0.0.00000000}.{abc}|\\Device\\x|1%b#',
    });
    expect(parseMuteLine('RESTORED 2')).toEqual({ kind: 'restored', count: 2 });
    expect(parseMuteLine('NOTE session x was already muted, and is left muted')).toEqual({
      kind: 'note',
      text: 'session x was already muted, and is left muted',
    });
  });

  it('reads nothing into what it does not know', () => {
    expect(parseMuteLine('')).toBeNull();
    expect(parseMuteLine('MUTED x y')).toBeNull();
    expect(parseMuteLine('RESTORED')).toBeNull();
    expect(parseMuteLine('Add-Type : error')).toBeNull();
  });
});

describe('the mute helper’s command', () => {
  it('runs the script on the app’s path, its hold file and the caller', () => {
    const { command, args } = muteCommand({
      exe: 'C:\\a b\\app.exe',
      hold: 'C:\\t\\h',
      parent: 42,
    });
    expect(command).toBe('powershell.exe');
    expect(args).toEqual([
      '-NoProfile',
      '-NonInteractive',
      '-File',
      MUTE_SCRIPT,
      '-Exe',
      'C:\\a b\\app.exe',
      '-Hold',
      'C:\\t\\h',
      '-Parent',
      '42',
    ]);
  });

  it('⛔ restores what it muted, and never leaves a session muted it found sounding', () => {
    // The script's contract, read from it: a session's state before is kept, the
    // restore is in a `finally`, and it unmutes only those that were not muted.
    const script = readFileSync(MUTE_SCRIPT, 'utf8');
    expect(script).toMatch(
      /finally \{\s*Say \('RESTORED ' \+ \[FreallyShowcase\.Quiet\]::Restore\(\)\)/,
    );
    // ⛔ Since 801582ed it keeps whether each session stays muted at the end (a session the app's
    // own exe muted before stays so; one a shared runtime left muted is unmuted).
    expect(script).toMatch(/Seen\[id\] = keeps;/);
    expect(script).toMatch(/if \(!Seen\.TryGetValue\(id, out keeps\) \|\| keeps\) return;/);
    // and it stops when the caller is gone, so a killed run cannot leave it muting
    expect(script).toMatch(/Get-Process -Id \$Parent/);
  });
});
