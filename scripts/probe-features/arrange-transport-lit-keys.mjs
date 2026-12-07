// A feature probe (TASK-902): the release app's Play, Stop and Record keys in each state the
// transport can be in, read from the real window: what each key says (`aria-pressed`), how it
// is drawn (its computed look), and a photograph. Both themes.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { firstRun, freshProfile, invoke, pause, poll, setTheme } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'keys');
const PROFILE = join(OUT, 'profile');
const PORT = 9369;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'arrange-transport-lit-keys.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
const seen = [];
let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};
/** ⛔ What each key says in each state (TASK-902). */
const WANT = {
  stopped: { play: 'false', stop: 'true', record: 'false' },
  playing: { play: 'true', stop: 'false', record: 'false' },
  countingIn: { play: 'false', stop: 'false', record: 'true' },
  recording: { play: 'true', stop: 'false', record: 'true' },
};

/** What the three keys say and how they are drawn, now. */
async function keys() {
  return win.evaluate(() => {
    const out = {};
    for (const role of ['play', 'stop', 'record']) {
      const key = globalThis.document.querySelector(`[data-testid="transport-${role}"]`);
      const look = globalThis.getComputedStyle(key);
      out[role] = {
        pressed: key.getAttribute('aria-pressed'),
        lit: key.getAttribute('data-lit'),
        capturing: key.getAttribute('data-capturing'),
        counting: key.getAttribute('data-counting'),
        disabled: key.disabled,
        background: look.backgroundImage === 'none' ? look.backgroundColor : look.backgroundImage,
        border: look.borderTopColor,
        colour: look.color,
        shadow: look.boxShadow,
      };
      // The LED pip: where it is against its key, and whether it is lit.
      const pip = key.querySelector('.wavelyne-kit-pip');
      if (pip !== null) {
        const at = pip.getBoundingClientRect();
        const box = key.getBoundingClientRect();
        out[role].pip = {
          inside:
            at.left >= box.left &&
            at.right <= box.right &&
            at.top >= box.top &&
            at.bottom <= box.bottom,
          lit: globalThis.getComputedStyle(pip).backgroundColor,
        };
      }
    }
    out.state = globalThis.document.querySelector('[data-testid="transport-state"]')?.textContent;
    return out;
  });
}

async function shot(theme, name) {
  // ⚠ The pointer parked away from the keys: a hover is its own look.
  await win.mouse.move(700, 400);
  await pause(350);
  const now = await keys();
  seen.push({ theme, name, ...now });
  await win
    .getByTestId('transport-cluster')
    .screenshot({ path: join(OUT, `${TAG}-${theme}-${name}.png`) });
  const want = WANT[name];
  check(
    `${theme} ${name}: Play ${want.play}, Stop ${want.stop}, Record ${want.record}`,
    ['play', 'stop', 'record'].every((role) => now[role].pressed === want[role]),
    `state="${now.state}" ` +
      ['play', 'stop', 'record'].map((role) => `${role}=${now[role].pressed}`).join(' '),
  );
  const dark = (colour) => colour === 'rgba(0, 0, 0, 0)' || colour === 'transparent';
  check(
    `${theme} ${name}: each pip sits on its own key, lit only on the key that is on`,
    ['play', 'stop'].every(
      (role) =>
        now[role].pip?.inside === true &&
        dark(now[role].pip.lit) === (now[role].pressed !== 'true'),
    ),
    ['play', 'stop'].map((role) => `${role} pip ${JSON.stringify(now[role].pip)}`).join(' '),
  );
  if (name === 'countingIn' || name === 'recording') {
    const filled = now.record.background === now.record.border;
    check(
      `${theme} ${name}: Record is ${name === 'recording' ? 'the filled key' : 'ringed, not filled'}`,
      name === 'recording'
        ? filled && now.record.capturing === 'true'
        : !filled && now.record.counting === 'true' && /inset/.test(now.record.shadow),
      `background ${now.record.background.slice(0, 40)} border ${now.record.border} shadow ${now.record.shadow.slice(0, 60)}`,
    );
  }
}

try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  const seam = await invoke(win, 'mixer_add_track', { kind: 'audio', name: 'Take' });
  const track = seam.arrangement.tracks.filter((each) => each.name === 'Take').at(-1);
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';

  for (const theme of [first, other]) {
    if (theme !== first) await setTheme(win, theme);
    await shot(theme, 'stopped');

    await win.getByTestId('transport-play').click();
    await poll(keys, (now) => /play/i.test(now.state ?? ''), 5000).catch(() => {});
    await shot(theme, 'playing');
    await win.getByTestId('transport-stop').click();
    await pause(500);

    // A take: arm, Record, photograph, Record again.
    const arm = win.getByTestId(`track-arm-${track.id}`);
    await arm.scrollIntoViewIfNeeded();
    if ((await arm.getAttribute('aria-pressed')) !== 'true') await arm.click();
    await pause(400);
    await invoke(win, 'transport_set_count_in', { mode: 'seconds', amount: 3 });
    await win.getByTestId('transport-record').click();
    await pause(900);
    await shot(theme, 'countingIn');
    await pause(3000);
    await shot(theme, 'recording');
    await win.getByTestId('transport-record').click();
    await poll(
      () => invoke(win, 'record_status'),
      (status) => status.finishing === false && status.writing === false,
      15_000,
    ).catch(() => {});
    await win.getByTestId('transport-stop').click();
    await pause(700);
    await invoke(win, 'transport_set_count_in', { mode: 'off', amount: 0 });
  }
  // The whole bar once, for the eye.
  await win.getByTestId('transport').screenshot({ path: join(OUT, `${TAG}-bar.png`) });
} finally {
  writeFileSync(join(OUT, `${TAG}.json`), JSON.stringify(seen, null, 2));
  await browser.close().catch(() => {});
  app.kill();
}
console.log(red === 0 ? 'all green' : `${red} red`);
process.exit(red === 0 ? 0 : 1);
