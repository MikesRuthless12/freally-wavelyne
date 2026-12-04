// A measurement (TASK-868): what the scrim's blur costs now that the release build
// draws it. The app's whole process tree over a few seconds, with the Headphones dialog closed
// and open, at rest and while a looped tune plays behind it (the meters moving under the blur).
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { costOver, pageOf } from '../../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  openPanel,
  pause,
  poll,
  windowOf,
} from '../../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'headphones-blur-cost',
);
const PROFILE = join(OUT, 'profile');
const SECONDS = 8;
const BAR = 960 * 4;
if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'modal-blur-cost.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

const app = await driveShippedApp(9376, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
const pid = app.child.pid;

const told = (name, cost) =>
  console.log(
    `${name.padEnd(34)} tree ${String(cost.cpu.total).padStart(6)} %  ` +
      `${Object.entries(cost.cpu.byKind)
        .map(([kind, percent]) => `${kind} ${percent}`)
        .join(
          ', ',
        )}  | busiest window: main ${cost.mainThread.busyPercent} %, compositor ${cost.mainThread.compositorPercent} %  | rest of machine ${cost.restOfMachine} %`,
  );

try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  // A tune that loops, so the meters move for as long as it plays.
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: 'Tone' });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === 'Tone')
    .at(-1);
  const at = (await invoke(win, 'device_rack', { track: made.id })).cards.length;
  await invoke(win, 'device_add', { track: made.id, uid: 'factory.grandpiano', at });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: 2 * BAR, source: null },
  });
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [made.id],
    fromTick: 0,
    toTick: 2 * BAR,
  });
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source: clips[0].sourceId,
      notes: [57, 60, 64, 69, 72, 69, 64, 60].map((pitch, index) => ({
        startTick: index * 960,
        lengthTicks: 900,
        pitch,
        velocity: 110,
      })),
    },
  });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: 2 * BAR, enabled: true },
  });

  await openPanel(win, 'mixer');
  const panel = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each?.visible === true,
    15_000,
  ).catch(() => null);
  const mix = panel?.page ?? win;
  await mix.getByTestId('mixer-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await pause(3000);

  const open = async () => {
    await mix.getByTestId('headphones-choose').click();
    await mix.getByTestId('headphones-dialog').waitFor({ state: 'visible', timeout: 5000 });
    await pause(1500);
  };
  const close = async () => {
    await mix.getByTestId('headphones-close').click();
    await mix.getByTestId('headphones-dialog').waitFor({ state: 'detached', timeout: 5000 });
    await pause(1500);
  };
  const blur = () =>
    mix.evaluate(() => {
      const scrim = globalThis.document.querySelector('[data-testid="headphones-scrim"]');
      return scrim === null ? null : globalThis.getComputedStyle(scrim).backdropFilter;
    });

  told('at rest, dialog closed', await costOver(pid, SECONDS));
  await open();
  console.log('the scrim computes to:', await blur());
  told('at rest, dialog open', await costOver(pid, SECONDS));
  await close();

  await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
  await invoke(win, 'transport_play');
  await pause(2500);
  told('playing, dialog closed', await costOver(pid, SECONDS));
  await open();
  told('playing, dialog open', await costOver(pid, SECONDS));
  await close();
  told('playing, dialog closed again', await costOver(pid, SECONDS));
  await invoke(win, 'transport_stop').catch(() => {});
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
