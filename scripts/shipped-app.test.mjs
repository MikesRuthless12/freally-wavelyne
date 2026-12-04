/**
 * ⛔⛔ **WHAT A LAUNCH HANDS THE APPLICATION: ITS ARGV AND ITS ENVIRONMENT.**
 *
 * ▶ `driveShippedApp` grew a scratch profile and launch arguments for
 * `scripts/probe-m1.mjs` (Phase M1, TASK-337). ⛔ The profile is the promise
 * that a probe never touches the owner's settings or projects, and a promise
 * nobody reads back is the one that quietly stops being kept — so these read
 * what a launched child **actually received**, through `driveShippedApp`
 * itself: a test of `launchPlan` alone would stay green while the launch built
 * its own environment beside it.
 *
 * ⚠ **A real child, not a mocked `spawn`.** Vitest hands `.mjs` imports to Node
 * untransformed, so `vi.mock('node:child_process')` never reaches
 * `lib/shipped-app.mjs` (the first version of this file found that out: the
 * real `spawn` ran). The "application" here is Node itself, with a preload
 * (`NODE_OPTIONS=--require`) that writes down its argv and environment; the
 * debugger poll is told it is open once that is written, and attaching then
 * fails on a port nothing listens on — the path that must also take the child
 * down again.
 */

import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { execFileSync, spawn } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  driveShippedApp,
  launchPlan,
  listsWavelyne,
  ownersProfile,
  scratchProfile,
} from './lib/shipped-app.mjs';

/** ⚠ Nothing listens here, so attaching fails at once. */
const PORT = 9399;

let dir = '';
let seen = '';
const options = process.env.NODE_OPTIONS;

/** The preload: what the child was given, written where the test reads it. */
const RECORDER = `
const { writeFileSync } = require('node:fs');
const keys = ['APPDATA', 'LOCALAPPDATA', 'WEBVIEW2_USER_DATA_FOLDER', 'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'];
writeFileSync(process.env.SHIPPED_APP_SEEN, JSON.stringify({
  argv: process.argv.slice(1),
  env: Object.fromEntries(keys.map((key) => [key, process.env[key] ?? null])),
  path: process.env.PATH ?? process.env.Path ?? null,
}));
process.exit(0);
`;

/**
 * Launches Node as the application; answers what it saw.
 *
 * ⛔ **Told that no Wavelyne runs** (`running`), because these read what a
 * launch hands its child, not the single-instance guard, which has its own
 * test below against a real stand-in. ⚠ They used to ask the machine: any
 * Wavelyne open anywhere (the owner's, or a probe's release build in another
 * worktree) made the guard refuse a launch with a profile or a project, the
 * bare `rejects.toThrow()` took that refusal for the attach failure, and the
 * test said "the child never ran" (TASK-679D, 2026-11-14).
 */
async function launch(launchOptions = {}) {
  const failed = await driveShippedApp(PORT, {
    exe: process.execPath,
    running: () => false,
    ...launchOptions,
  }).then(
    () => null,
    (error) => error,
  );
  expect(failed, 'the launch must fail at the attach, nothing listens').toBeInstanceOf(Error);
  expect(String(failed?.message)).not.toMatch(/already running/);
  expect(existsSync(seen), 'the child never ran').toBe(true);
  return JSON.parse(readFileSync(seen, 'utf8'));
}

/**
 * ⚠ A stand-in named like the built exe, kept running for the test: Windows'
 * own `ping`, so `tasklist` lists a real process by that name.
 */
function anWavelyneRuns() {
  const stand = join(dir, 'freally-wavelyne.exe');
  copyFileSync(join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'PING.EXE'), stand);
  const child = spawn(stand, ['-n', '60', '127.0.0.1'], { stdio: 'ignore' });
  return () => {
    try {
      execFileSync('taskkill', ['/F', '/PID', String(child.pid)], { stdio: 'ignore' });
    } catch {
      /* already gone */
    }
  };
}

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'shipped-app-'));
  seen = join(dir, 'seen.json');
  const recorder = join(dir, 'recorder.cjs');
  writeFileSync(recorder, RECORDER);
  // ⚠ Forward slashes: `NODE_OPTIONS` reads a backslash inside quotes as an
  // escape, and a Windows path came through it with every separator gone.
  process.env.NODE_OPTIONS = `--require "${recorder.replaceAll('\\', '/')}"`;
  process.env.SHIPPED_APP_SEEN = seen;
  // ⚠ The debugger is "open" once the child has written what it saw, so the
  // launch never races its own record.
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => {
      const deadline = Date.now() + 10_000;
      while (!existsSync(seen) && Date.now() < deadline) {
        await new Promise((resolve) => setTimeout(resolve, 25));
      }
      return { ok: true };
    }),
  );
  vi.spyOn(console, 'log').mockImplementation(() => {});
});

afterEach(() => {
  if (options === undefined) delete process.env.NODE_OPTIONS;
  else process.env.NODE_OPTIONS = options;
  delete process.env.SHIPPED_APP_SEEN;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  rmSync(dir, { recursive: true, force: true });
});

describe('driveShippedApp — what the application is given', () => {
  it("keeps today's callers as they were: no argv, the parent's folders, the debugger port (the control)", async () => {
    const got = await launch();
    expect(got.argv).toEqual([]);
    expect(got.env).toEqual({
      APPDATA: process.env.APPDATA ?? null,
      LOCALAPPDATA: process.env.LOCALAPPDATA ?? null,
      WEBVIEW2_USER_DATA_FOLDER: process.env.WEBVIEW2_USER_DATA_FOLDER ?? null,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    });
  });

  it('⛔ hands `args` to the executable as its argv, as a double-click hands it a project', async () => {
    const project = join(dir, 'M1 Probe.wavelyne');
    const got = await launch({ args: [project] });
    expect(got.argv).toEqual([project]);
  }, 20_000);

  it("⛔⛔ points the child's APPDATA, LOCALAPPDATA and WebView2 folder into the profile, and makes them", async () => {
    const profile = join(dir, 'profile');
    const got = await launch({ profile });
    expect(got.env).toEqual({
      APPDATA: join(profile, 'Roaming'),
      LOCALAPPDATA: join(profile, 'Local'),
      // ⚠ The one that moves WebView2's profile: Tauri asks Windows for the
      // known folder, which `LOCALAPPDATA` does not change.
      WEBVIEW2_USER_DATA_FOLDER: join(profile, 'Local', 'com.freally.wavelyne'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    });
    // ⚠ Everything else is the parent's.
    expect(got.path).toBe(process.env.PATH ?? process.env.Path ?? null);
    for (const folder of Object.values(scratchProfile(profile))) {
      expect(existsSync(folder), folder).toBe(true);
    }
  }, 20_000);

  it.skipIf(process.platform !== 'win32')(
    "⛔ reads the same whatever else runs on the machine: an Wavelyne open elsewhere doesn't stop it",
    async () => {
      const stop = anWavelyneRuns();
      try {
        await new Promise((resolve) => setTimeout(resolve, 300));
        const profile = join(dir, 'profile');
        const got = await launch({ profile, args: [join(dir, 'a.wavelyne')] });
        expect(got.argv).toEqual([join(dir, 'a.wavelyne')]);
        expect(got.env.APPDATA).toBe(join(profile, 'Roaming'));
      } finally {
        stop();
      }
    },
    30_000,
  );
  it('⛔ adds `browserArgs` after the debugger port, and nothing when given none (TASK-679B)', async () => {
    const got = await launch({ browserArgs: ['--disable-renderer-backgrounding', '--x-y'] });
    expect(got.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS).toBe(
      `--remote-debugging-port=${PORT} --disable-renderer-backgrounding --x-y`,
    );
    expect(launchPlan(PORT, { exe: 'x.exe' }, {}).env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS).toBe(
      `--remote-debugging-port=${PORT}`,
    );
  }, 20_000);

  it('refuses a browser argument that is not one switch', () => {
    expect(() => launchPlan(PORT, { exe: 'x.exe', browserArgs: ['--a --b'] }, {})).toThrow(
      /one switch/,
    );
    expect(() => launchPlan(PORT, { exe: 'x.exe', browserArgs: ['nope'] }, {})).toThrow(
      /one switch/,
    );
  });
});

describe('driveShippedApp — an Wavelyne already open', () => {
  it.skipIf(process.platform !== 'win32')(
    "⛔⛔ refuses a profile or a project while one runs: it would be handed the argv, on the owner's profile",
    async () => {
      const stop = anWavelyneRuns();
      try {
        await new Promise((resolve) => setTimeout(resolve, 300));
        await expect(
          driveShippedApp(PORT, { exe: process.execPath, profile: join(dir, 'p') }),
        ).rejects.toThrow(/already running/);
        await expect(
          driveShippedApp(PORT, { exe: process.execPath, args: ['x.wavelyne'] }),
        ).rejects.toThrow(/already running/);
        expect(existsSync(seen), 'a refused launch still started the child').toBe(false);
        // ⚠ And today's callers, which carry neither, are not asked.
        await launch();
      } finally {
        stop();
      }
    },
    // ⚠ Three reads of Windows' process list and a launch. Alone it takes a few
    // seconds; beside 580 other test files it took 32 s and 47 s (2026-11-15), so
    // 30 s was red on time while every answer was right.
    120_000,
  );
});

describe('listsWavelyne — reading tasklist', () => {
  it('knows the built name and the installed one, and nothing else', () => {
    expect(listsWavelyne('"freally-wavelyne.exe","1234","Console","1","250,000 K"\r\n')).toBe(
      true,
    );
    expect(
      listsWavelyne('"explorer.exe","1","Console","1","9 K"\r\n"Freally Wavelyne.exe","2"'),
    ).toBe(true);
    expect(listsWavelyne('"explorer.exe","1","Console","1","9 K"\r\n')).toBe(false);
    // ⚠ A name that only contains it is another program.
    expect(listsWavelyne('"not-freally-wavelyne.exe","3"')).toBe(false);
  });
});

describe('launchPlan', () => {
  it("⛔ drops the parent's other spellings, which Windows would read as the same variable", () => {
    const base = { AppData: 'C:\\owner\\Roaming', LocalAppData: 'C:\\owner\\Local', Path: 'p' };
    const { env } = launchPlan(PORT, { exe: 'x.exe', profile: join(dir, 'p') }, base);
    expect(Object.keys(env).filter((key) => key.toUpperCase() === 'APPDATA')).toEqual(['APPDATA']);
    expect(Object.keys(env).filter((key) => key.toUpperCase() === 'LOCALAPPDATA')).toEqual([
      'LOCALAPPDATA',
    ]);
    expect(env.Path).toBe('p');
    // ⚠ And the parent's is left as it was.
    expect(base.AppData).toBe('C:\\owner\\Roaming');
  });

  it('copies the argv rather than sharing it', () => {
    const args = ['a.wavelyne'];
    const plan = launchPlan(PORT, { exe: 'x.exe', args }, {});
    args.push('b');
    expect(plan.args).toEqual(['a.wavelyne']);
  });
});

describe('ownersProfile — what a scratch run must leave alone', () => {
  it('is the store under APPDATA and the WebView2 folder under LOCALAPPDATA', () => {
    expect(ownersProfile({ APPDATA: 'R', LOCALAPPDATA: 'L' })).toEqual({
      store: join('R', 'Freally Wavelyne'),
      webview: join('L', 'com.freally.wavelyne'),
    });
    expect(ownersProfile({})).toEqual({ store: null, webview: null });
  });
});
