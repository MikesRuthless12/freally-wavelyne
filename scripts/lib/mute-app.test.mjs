import { spawnSync } from 'node:child_process';

import { describe, expect, it } from 'vitest';

import { MUTE_SCRIPT } from './mute-app.mjs';

const APP = 'C:\\Apps\\Freally Wavelyne\\freally-wavelyne.exe';
const WEBVIEW =
  'C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\157.0.4341.46\\msedgewebview2.exe';

/** What the helper does at its end with a session of `image` it found `wasMuted`: keep or unmute. */
function decide(image, wasMuted) {
  const run = spawnSync(
    'powershell.exe',
    [
      '-NoProfile',
      '-NonInteractive',
      '-File',
      MUTE_SCRIPT,
      '-Exe',
      APP,
      '-Decide',
      '-Image',
      image,
      ...(wasMuted ? ['-WasMuted'] : []),
    ],
    { encoding: 'utf8', timeout: 60_000 },
  );
  return `${run.stdout}${run.stderr}`.trim();
}

/**
 * ⛔⛔ **A SHARED PROGRAM IS NEVER LEFT MUTED** (2026-11-17). Windows remembers a session's mute
 * against its executable's path, and WebView2's runtime (`msedgewebview2.exe`) is one path shared
 * by every app on the machine. A run whose app closed before its sessions were put back left that
 * mute behind; every later run found it "already muted" and left it so; and every Freally app's
 * intro was silent (the owner: *"i didn't hear it last time"*; MIDI Master's session found it).
 */
describe.skipIf(process.platform !== 'win32')('the mute helper, at its end', () => {
  it('⛔⛔ unmutes the WebView2 runtime it found muted: a mute shared by every app', () => {
    expect(decide(WEBVIEW, true)).toBe('unmute');
  }, 60_000);

  it('keeps a mute the app’s own program had before it began (the producer’s choice)', () => {
    expect(decide(APP, true)).toBe('keep');
    expect(decide('C:\\Apps\\Freally Wavelyne\\wavelyne-hostproc.exe', true)).toBe('keep');
  }, 60_000);

  it('unmutes every session it muted itself', () => {
    expect(decide(WEBVIEW, false)).toBe('unmute');
    expect(decide(APP, false)).toBe('unmute');
  }, 60_000);
});

/** Whether the helper mutes a session of `image` at all: mute or leave. */
function mutes(image) {
  const run = spawnSync(
    'powershell.exe',
    [
      '-NoProfile',
      '-NonInteractive',
      '-File',
      MUTE_SCRIPT,
      '-Exe',
      APP,
      '-DecideMute',
      '-Image',
      image,
    ],
    { encoding: 'utf8', timeout: 60_000 },
  );
  return `${run.stdout}${run.stderr}`.trim();
}

/**
 * ⛔⛔ **AND A SHARED PROGRAM IS NEVER MUTED AT ALL** (2026-11-17, the second time). Restoring at
 * the end cannot help a session that ended first: a render whose app closed under it (MIDI
 * Master's, "Target page closed") left WebView2's runtime muted again within the hour. So the
 * helper mutes only the app's own programs, and a page is silenced with the browser's own
 * `--mute-audio` switch, which nothing remembers.
 */
describe.skipIf(process.platform !== 'win32')('the mute helper, at its start', () => {
  it('⛔⛔ leaves the WebView2 runtime alone: its mute would be every app’s', () => {
    expect(mutes(WEBVIEW)).toBe('leave');
  }, 60_000);

  it('mutes the app’s own programs', () => {
    expect(mutes(APP)).toBe('mute');
    expect(mutes('C:\\Apps\\Freally Wavelyne\\wavelyne-hostproc.exe')).toBe('mute');
  }, 60_000);
});
