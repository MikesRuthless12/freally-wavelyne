// A feature probe (TASK-679D): what the main window's page does while the session plays.
// The JS sampling profiler and the page's own rendering metrics, over a bare debugger session.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { SESSION, addTrack, pageOf } from '../../perf-app.mjs';
import { withPage } from '../../lib/perf-measure.mjs';
import { firstRun, freshProfile, invoke, pause } from '../../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'hunt');
const PROFILE = join(OUT, 'profile');
const PORT = 9357;
const SECONDS = Number(process.argv[2] ?? 8);
const PLAY = process.argv[3] !== 'stopped';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'play-hunt.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -40 });
  for (const track of SESSION) await addTrack(win, track);
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: 16 * 3840, enabled: true },
  }).catch(() => {});
  const listening = await invoke(win, 'transport_listening').catch(() => null);
  if (listening?.mode !== 'song') {
    await invoke(win, 'transport_listen', { mode: 'song', pattern: null }).catch(() => {});
  }
  if (PLAY) {
    await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
    await invoke(win, 'transport_play');
  }
  await pause(4000);
  await browser.close().catch(() => {});

  const result = await withPage(PORT, 'main', async (page) => {
    await page.send('Performance.enable');
    const before = await page.send('Performance.getMetrics');
    await page.send('Profiler.enable');
    await page.send('Profiler.setSamplingInterval', { interval: 250 });
    await page.send('Profiler.start');
    await pause(SECONDS * 1000);
    const { profile } = await page.send('Profiler.stop');
    const after = await page.send('Performance.getMetrics');
    return { profile, before: before.metrics, after: after.metrics };
  });

  const metric = (list, name) => list.find((each) => each.name === name)?.value ?? 0;
  console.log(`── the page's own metrics over ${SECONDS} s (${PLAY ? 'playing' : 'stopped'}) ──`);
  for (const name of [
    'TaskDuration',
    'ScriptDuration',
    'LayoutDuration',
    'RecalcStyleDuration',
    'V8CompileDuration',
    'LayoutCount',
    'RecalcStyleCount',
  ]) {
    const delta = metric(result.after, name) - metric(result.before, name);
    const shown = name.endsWith('Duration')
      ? `${((delta / SECONDS) * 100).toFixed(2)} % of the main thread`
      : `${(delta / SECONDS).toFixed(1)} a second`;
    console.log(`  ${name}: ${shown}`);
  }
  console.log(
    `  nodes ${metric(result.after, 'Nodes')}, listeners ${metric(result.after, 'JSEventListeners')}, heap ${(metric(result.after, 'JSHeapUsedSize') / 1048576).toFixed(1)} MB`,
  );

  // Self time by function.
  const { nodes, samples, timeDeltas } = result.profile;
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const self = new Map();
  let total = 0;
  samples.forEach((id, index) => {
    const took = timeDeltas[index] ?? 0;
    total += took;
    self.set(id, (self.get(id) ?? 0) + took);
  });
  const rows = [...self.entries()]
    .map(([id, micros]) => ({ node: byId.get(id), micros }))
    .sort((a, b) => b.micros - a.micros);
  const dist = join(resolve('dist'), 'assets');
  const sources = new Map();
  const snippet = (frame) => {
    const file = frame.url.split('/').pop();
    if (!file || !file.endsWith('.js')) return '';
    if (!sources.has(file)) {
      try {
        const found = readdirSync(dist).find((each) => each === file);
        sources.set(file, found ? readFileSync(join(dist, found), 'utf8').split('\n') : null);
      } catch {
        sources.set(file, null);
      }
    }
    const lines = sources.get(file);
    if (!lines) return '';
    const line = lines[frame.lineNumber] ?? '';
    return line
      .slice(Math.max(0, frame.columnNumber - 10), frame.columnNumber + 150)
      .replace(/\s+/g, ' ');
  };
  console.log(`── self time, of ${(total / 1000).toFixed(0)} ms sampled ──`);
  for (const { node, micros } of rows.slice(0, 28)) {
    const frame = node.callFrame;
    const share = ((micros / total) * 100).toFixed(1);
    const where = frame.url
      ? `${frame.url.split('/').pop()}:${frame.lineNumber}:${frame.columnNumber}`
      : '';
    console.log(`  ${share.padStart(5)} %  ${frame.functionName || '(anonymous)'}  ${where}`);
    const text = snippet(frame);
    if (text) console.log(`           ${text}`);
  }
  writeFileSync(join(OUT, 'profile.cpuprofile'), JSON.stringify(result.profile));
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
