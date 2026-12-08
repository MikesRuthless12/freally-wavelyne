import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import { GIF, WORK, clipSteps, commandLine, findBlender } from './promo.mjs';
import {
  DOCKED,
  numbered,
  PLUGIN_PORT,
  PORT,
  VIDEOS,
  launchVars,
  ownerFolders,
  tourSteps,
} from './showcase.mjs';

const take = { seconds: 52, drop: 9.5, end: 47.5 };
const blender = 'C:\\Tools\\blender\\blender.exe';

describe('a promo take’s steps', () => {
  it('⛔ scores, beats, muxes and GIFs it, in that order, each judged by what it makes', () => {
    const steps = clipSteps('promo-song', take, { blender });
    expect(steps.map((step) => step.made)).toEqual([
      join(WORK, 'promo-song-score.json'),
      join(WORK, 'promo-song-beat.wav'),
      join(WORK, 'promo-song.webm'),
      join(WORK, 'promo-song-gif'),
      join(WORK, 'promo-song.gif'),
    ]);
    const [, beat, mux, frames, gif] = steps;
    expect(beat.command).toBe(blender);
    expect(beat.args).toEqual([
      '-b',
      '--factory-startup',
      '--python',
      join(ROOT, 'scripts', 'promo-beat.py'),
      '--',
      '--score',
      join(WORK, 'promo-song-score.json'),
      '--out',
      join(WORK, 'promo-song-beat.wav'),
    ]);
    expect(mux.args.slice(4)).toEqual([
      '--',
      '--video',
      join(VIDEOS, 'promo-song.webm'),
      '--audio',
      join(WORK, 'promo-song-beat.wav'),
      '--out',
      join(WORK, 'promo-song.webm'),
    ]);
    // twelve seconds from two before the drop, 960 wide, 15 fps (MIDI Master's GIFs)
    expect(frames.args.slice(5)).toEqual([
      join(WORK, 'promo-song.webm'),
      join(WORK, 'promo-song-gif'),
      '12.000',
      String(GIF.width),
      String(GIF.fps),
      'BMP',
      '7.500',
    ]);
    expect(gif.command).toBe(process.execPath);
    expect(gif.args).toEqual([
      join(ROOT, 'scripts', 'gif-write.mjs'),
      join(WORK, 'promo-song-gif'),
      join(WORK, 'promo-song.gif'),
      '15',
    ]);
  });

  it('copies the clip and its GIF only when asked', () => {
    expect(clipSteps('promo-song', take, { blender })).toHaveLength(5);
    const copied = clipSteps('promo-song', take, { blender, out: 'D:\\clips' });
    expect(copied).toHaveLength(6);
    expect(copied.at(-1)?.say).toMatch(/copied to D:\\clips/);
  });

  it('says the score in its plan, and holds places for a take not filmed yet', () => {
    expect(clipSteps('promo-song', take, { blender })[0].say).toMatch(/the drop at 9\.50 s/);
    const unfilmed = clipSteps('promo-song', null, { blender });
    expect(unfilmed[3].args).toContain('<drop − 2 s>');
    expect(() => unfilmed[0].act?.()).toThrow(/no take to score/);
  });

  it('prints a command with its paths from the repository’s root', () => {
    const [, beat] = clipSteps('promo-song', take, { blender });
    expect(commandLine(beat)).toBe(
      `${blender.replaceAll('\\', '/')} -b --factory-startup --python scripts/promo-beat.py -- ` +
        '--score target/showcase/promo/promo-song-score.json --out target/showcase/promo/promo-song-beat.wav',
    );
  });

  it('takes Blender from BLENDER first', () => {
    expect(findBlender({ BLENDER: 'X:\\b\\blender.exe' })).toBe('X:\\b\\blender.exe');
  });
});

describe('the showcase’s launch', () => {
  it('⛔ measures the owner’s Wavelyne and MIDI Master folders, before and after', () => {
    const env = { APPDATA: 'C:\\U\\Roaming', TEMP: 'C:\\U\\Temp' };
    expect(
      ownerFolders({ store: 'C:\\U\\Roaming\\Freally Wavelyne', webview: 'C:\\U\\L\\x' }, env),
    ).toEqual([
      'C:\\U\\Roaming\\Freally Wavelyne',
      'C:\\U\\L\\x',
      join('C:\\U\\Roaming', 'Freally MIDI Master'),
      join('C:\\U\\Temp', 'freally-midi-master-webview'),
    ]);
    expect(ownerFolders({ store: null, webview: null }, {})).toEqual([]);
  });

  it('⛔ puts TEMP in the scratch profile and opens MIDI Master’s own debugger', () => {
    const vars = launchVars('C:\\scratch\\profile', PLUGIN_PORT);
    expect(vars).toEqual({
      TEMP: join('C:\\scratch\\profile', 'Temp'),
      TMP: join('C:\\scratch\\profile', 'Temp'),
      FMM_WEBVIEW_CDP_PORT: String(PLUGIN_PORT),
    });
    // ⚠ The WebView2 profile folder is launchPlan's, and never set a second way here.
    expect(vars).not.toHaveProperty('WEBVIEW2_USER_DATA_FOLDER');
    expect(PLUGIN_PORT).not.toBe(PORT);
  });

  it('⛔ plans the mute before the launch, the first run, the docking, then the tour and the guard', () => {
    const steps = tourSteps('promo-song.tour.ts', { exe: 'X:\\freally-wavelyne.exe' }).join('\n');
    const order = ['mute', 'launch', 'first run', 'docked', 'the tour:', 'the guard:', 'put back'];
    const at = order.map((word) => steps.indexOf(word));
    expect(at.every((place) => place >= 0)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
    expect(steps).toContain(DOCKED.join(' and '));
    expect(steps).toContain('its marks in .json');
    const audible = tourSteps('face-eq.tour.ts', { exe: 'X:\\a.exe', audible: true }).join('\n');
    expect(audible).toMatch(/NOT muted/);
    expect(audible).not.toContain('its marks');
  });
});

describe('a plan, printed', () => {
  it('numbers the steps and hangs a step’s next line under it', () => {
    expect(numbered(['one', '  more of one', 'two'], '> ')).toEqual([
      '> 1. one',
      '>      more of one',
      '> 2. two',
    ]);
  });
});

describe('the promo clip’s encoding', () => {
  // ⛔ c5 of M12–M14's legal check (2026-12-07), decided by the rules: H.264 and AAC need paid
  // patent-pool licences; VP9 and Opus are licensed royalty-free to everyone. The muxer asks
  // Blender's FFmpeg for VP9 and Opus in a WebM, and names no H.264, MPEG-4 or AAC.
  it('⛔ is VP9 and Opus in a WebM, never H.264 or AAC', () => {
    const mux = readFileSync(join(ROOT, 'scripts', 'promo-mux.py'), 'utf8');
    const code = mux
      .split('\n')
      .filter((line) => !line.trimStart().startsWith('#'))
      .join('\n')
      .replace(/"""[\s\S]*?"""/, '');
    expect(code).toMatch(/f\.format = "WEBM"/);
    expect(code).toMatch(/f\.codec = "WEBM"/);
    expect(code).toMatch(/f\.audio_codec = "OPUS"/);
    expect(code).not.toMatch(/H264|"MPEG4"|"AAC"/);
  });
});
