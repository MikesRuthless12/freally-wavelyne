/**
 * ⛔⛔ **THE APPLICATION FILMED SILENT** (TASK-679B: *"It is silent and in
 * English, as MIDI Master's are"*).
 *
 * ▶ Freally MIDI Master films its standalone with `--backend dummy`, which
 * opens no audio device. Wavelyne's release build has no dummy backend (Phase
 * MR's app leg builds one, TASK-320), and every release-window probe opens the
 * real device (`scripts/probe-m1.mjs`' header says so). A take's picture holds
 * no sound either way — the screencast is pictures — so what "silent" protects
 * is the room: nothing should come out of the machine's speakers while a tour
 * plays its transport, auditions a preset or opens a dialog (the interface
 * sounds are on by default, `crates/wavelyne-app/src/uisfx.rs`).
 *
 * ▶ So the release app runs **exactly as it ships** — its engine, meters,
 * faces and playhead all real — and Windows is asked to mute what it plays:
 * `mute-app.ps1` mutes every audio session (`ISimpleAudioVolume`) whose process
 * is the application or one of its descendants, found by the executable's path,
 * for as long as a hold file exists. Nothing in the application changes.
 *
 * ⚠ **Put back before the application closes.** Windows remembers a session's
 * mute against the executable's path, so a mute left behind would silence the
 * next launch of `target/release/freally-wavelyne.exe`. {@link MutedApp.restore}
 * removes the hold file and waits for `RESTORED`; the script also restores when
 * the caller's process is gone. ⛔ **Call it before killing the app**: a session
 * that has ended cannot be unmuted.
 *
 * ⛔⛔ **A shared program is never left muted** (2026-11-17). WebView2's runtime,
 * `msedgewebview2.exe`, is one path for every app on the machine. A run that
 * killed the app before restoring left it muted; every later run found it
 * "already muted" and kept it so; and every Freally app's intro played silent.
 * Only the app's own programs keep a mute they had before (`mute-app.test.mjs`).
 *
 * ⚠ **Shared mode only.** A device opened exclusively has no session to mute;
 * the scratch profile's default is shared (`wavelyne_app::audio`'s
 * `lowLatencyShared`). The caller waits for a `MUTED` line and refuses to film
 * without one unless told the sound may be heard (`--audible`).
 *
 * ⚠ Windows only, as everything that drives the shipped window is.
 */

import { spawn } from 'node:child_process';
import { existsSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

/** The script that does the muting. */
export const MUTE_SCRIPT = join(dirname(fileURLToPath(import.meta.url)), 'mute-app.ps1');

/**
 * ⛔⛔ **THE PAGE IS SILENCED BY THE BROWSER, NEVER BY WINDOWS** (2026-11-17). The WebView2 runtime
 * is one program for every app on the machine, and a mute Windows keeps against it silenced every
 * Freally intro, twice in an hour. `mute-app.ps1` leaves its sessions alone; a launch that must be
 * silent passes this switch to the page (`browserArgs`), and nothing outlives the process.
 */
export const PAGE_SILENT = '--mute-audio';

/**
 * One line of `mute-app.ps1`, read: `ready`, `muted` (`pid`, `id`), `note`
 * (`text`), `restored` (`count`), or `null` for anything else.
 *
 * @param {string} line
 */
export function parseMuteLine(line) {
  const text = line.trim();
  if (text === 'READY') return { kind: 'ready' };
  let m = /^MUTED (\d+) (.+)$/.exec(text);
  if (m) return { kind: 'muted', pid: Number(m[1]), id: m[2] };
  m = /^RESTORED (\d+)$/.exec(text);
  if (m) return { kind: 'restored', count: Number(m[1]) };
  m = /^NOTE (.+)$/.exec(text);
  if (m) return { kind: 'note', text: m[1] };
  return null;
}

/** The PowerShell command line that runs the script. */
export function muteCommand({ exe, hold, parent = process.pid }) {
  return {
    command: 'powershell.exe',
    args: [
      '-NoProfile',
      '-NonInteractive',
      '-File',
      MUTE_SCRIPT,
      '-Exe',
      exe,
      '-Hold',
      hold,
      '-Parent',
      String(parent),
    ],
  };
}

/**
 * @typedef {object} MutedApp
 * @property {(timeout: number) => Promise<number>} firstMuted resolves with how
 *   many sessions are muted once one is, rejects after `timeout` ms or if the
 *   script ends first
 * @property {() => number} sessions how many sessions have been muted
 * @property {() => Promise<number | null>} restore unmutes and ends the script:
 *   how many it unmuted, or `null` if it did not say within 15 s
 * @property {string[]} said every line the script printed
 */

/**
 * ⛔ **Starts muting `exe`'s sessions**, before the application is launched, so
 * a sound at start-up (the licence dialog's own) is caught as soon as its
 * session exists.
 *
 * @param {{ exe: string, hold: string, log?: (line: string) => void }} options
 * @returns {MutedApp}
 */
export function muteApp({ exe, hold, log = (line) => console.log(`  ${line}`) }) {
  writeFileSync(hold, 'mute-app.ps1 keeps the app muted while this file exists\n');
  const { command, args } = muteCommand({ exe, hold });
  const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  const said = [];
  let muted = 0;
  let restored = null;
  let ended = false;
  const waiters = new Set();
  const settle = () => {
    for (const waiter of waiters) waiter();
  };
  let rest = '';
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    rest += chunk;
    const lines = rest.split(/\r?\n/);
    rest = lines.pop() ?? '';
    for (const line of lines) {
      if (line.trim() === '') continue;
      said.push(line);
      const read = parseMuteLine(line);
      if (read?.kind === 'muted') {
        muted += 1;
        log(`🔇 muted the app's audio session (process ${read.pid})`);
      } else if (read?.kind === 'restored') {
        restored = read.count;
      } else if (read?.kind === 'note') {
        log(`⚠ ${read.text}`);
      }
    }
    settle();
  });
  child.stderr.setEncoding('utf8');
  child.stderr.on('data', (chunk) => {
    for (const line of chunk.split(/\r?\n/)) if (line.trim()) said.push(`stderr: ${line}`);
  });
  child.on('close', () => {
    ended = true;
    settle();
  });
  child.on('error', (error) => {
    said.push(`error: ${error.message}`);
    ended = true;
    settle();
  });

  /** Resolves when `done()` holds, or with `false` after `ms`. */
  const until = (done, ms) =>
    new Promise((resolve) => {
      if (done()) return resolve(true);
      const timer = setTimeout(() => {
        waiters.delete(check);
        resolve(false);
      }, ms);
      const check = () => {
        if (!done()) return;
        clearTimeout(timer);
        waiters.delete(check);
        resolve(true);
      };
      waiters.add(check);
    });

  return {
    said,
    sessions: () => muted,
    async firstMuted(timeout) {
      await until(() => muted > 0 || ended, timeout);
      if (muted > 0) return muted;
      const why = said
        .filter((line) => /^(stderr|error)/.test(line))
        .slice(0, 3)
        .join(' | ');
      throw new Error(
        ended
          ? `the mute helper ended before muting anything${why ? `: ${why}` : ''}`
          : `no audio session of the app appeared within ${timeout} ms to mute ` +
              '(a device opened exclusively, or no output device)',
      );
    },
    async restore() {
      if (existsSync(hold)) rmSync(hold, { force: true });
      await until(() => restored !== null || ended, 15_000);
      if (!ended) child.kill();
      return restored;
    },
  };
}
