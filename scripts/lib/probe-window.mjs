/**
 * ⛔ **What every phase's release-window probe needs, once** — the scratch
 * profile, the fixture, the first run, the guard's ears and the owner's own
 * folders measured before and after.
 *
 * ▶ Written for `probe-m2.mjs` (Phase M2, 2026-10-30) from `probe-m1.mjs`'s
 * own helpers; `probe-m1.mjs` keeps its copies as the record of the run that
 * closed M1. A later probe imports these rather than copying them a third time.
 */

import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './files.mjs';
import { maximise } from './shipped-app.mjs';

/** PASS/FAIL lines, kept for the summary. */
export function checker() {
  const results = [];
  const check = (name, ok, detail = '') => {
    results.push({ name, ok });
    console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `  — ${detail}` : ''}`);
  };
  return { results, check };
}

/**
 * ⛔ **An empty profile, so the run is a first run every time.**
 *
 * ⚠ A folder is only ever deleted when it carries `mark`: `<out>` comes from
 * the command line, and `<out>/profile` could be somebody's.
 */
export function freshProfile(profile, mark, who) {
  if (existsSync(profile)) {
    if (!existsSync(mark)) {
      throw new Error(`${profile} is there and this probe did not make it: choose another <out>`);
    }
    rmSync(profile, { recursive: true, force: true });
  }
  mkdirSync(profile, { recursive: true });
  writeFileSync(mark, `${who} made this folder and deletes it on its next run\n`);
}

/** ⛔ The fixture, built and run through cargo. Answers its `expected.json`. */
export function buildFixture(fixture) {
  console.log('▶ the fixture: cargo run -p wavelyne-app --example probe_project');
  const made = spawnSync(
    'cargo',
    ['run', '-p', 'wavelyne-app', '--example', 'probe_project', '--', fixture],
    {
      cwd: ROOT,
      stdio: 'inherit',
      // ⚠ Four jobs unless the caller says otherwise: this machine is shared
      // with other sessions' CI (`~/.claude/CLAUDE.md`).
      env: { ...process.env, CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? '4' },
    },
  );
  if (made.status !== 0) throw new Error(`the fixture was not made (cargo exited ${made.status})`);
  return JSON.parse(readFileSync(join(fixture, 'expected.json'), 'utf8'));
}

/** Every file and folder under `dir`, with its size and time. */
export function footprint(dir) {
  const seen = new Map();
  if (dir === null || !existsSync(dir)) return seen;
  const visit = (at) => {
    let entries = [];
    try {
      entries = readdirSync(at, { withFileTypes: true });
    } catch {
      return; // ⚠ A folder locked or gone mid-walk; what was read is still compared.
    }
    for (const entry of entries) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) {
        seen.set(path, 'folder');
        visit(path);
        continue;
      }
      try {
        const { size, mtimeMs } = statSync(path);
        seen.set(path, `${size}:${mtimeMs}`);
      } catch {
        /* gone between the listing and the stat */
      }
    }
  };
  visit(dir);
  return seen;
}

/** What differs between two footprints, as sentences. */
export function differences(before, after) {
  const out = [];
  for (const [path, was] of after) {
    if (!before.has(path)) out.push(`new ${path}`);
    else if (before.get(path) !== was) out.push(`changed ${path}`);
  }
  for (const path of before.keys()) if (!after.has(path)) out.push(`gone ${path}`);
  return out;
}

/** ⛔ The main window, not the splash: both are pages of one WebView2 browser. */
export async function mainWindow(page, bootMs) {
  const context = page.context();
  const deadline = Date.now() + bootMs;
  for (;;) {
    const main = context.pages().find((candidate) => !candidate.url().includes('splash'));
    if (main !== undefined) return main;
    if (Date.now() > deadline) throw new Error(`no main window within ${bootMs} ms`);
    await context.waitForEvent('page', { timeout: 1000 }).catch(() => {});
  }
}

/** Calls a command from the page, through the runtime the page really uses. */
export function invoke(page, command, args) {
  return page.evaluate(
    ({ command, args }) => globalThis.__TAURI_INTERNALS__.invoke(command, args),
    { command, args },
  );
}

/** The tracks the arrangement draws: `{ id, kind }`, top to bottom. */
export function trackHeaders(page) {
  return page.evaluate(() =>
    [...globalThis.document.querySelectorAll('[data-testid^="track-header-"]')].map((header) => ({
      id: header.getAttribute('data-testid').slice('track-header-'.length),
      kind: header.getAttribute('data-kind'),
    })),
  );
}

/**
 * ⛔ **Right-clicks the first clip on `track` and leaves its menu open**, if
 * the menu has `entry`. The arrangement is one canvas, so a few points along
 * the track's row find the clip whatever the zoom.
 */
export async function openClipMenu(page, track, entry) {
  const header = await page.getByTestId(`track-header-${track}`).boundingBox();
  const canvas = await page.getByTestId('arrangement-canvas').boundingBox();
  if (header === null || canvas === null) return false;
  const y = header.y + header.height / 2;
  for (const dx of [40, 80, 140, 220, 320]) {
    await page.mouse.click(canvas.x + dx, y, { button: 'right' });
    const open = await page
      .getByTestId('clip-menu')
      .waitFor({ state: 'visible', timeout: 1500 })
      .then(() => true)
      .catch(() => false);
    if (open && (await page.getByTestId(entry).count()) > 0) return true;
    if (open) await page.keyboard.press('Escape');
  }
  return false;
}

/** A neutral place for the pointer: the empty ground low on the arrangement. */
export async function parkPointer(page) {
  const canvas = await page.getByTestId('arrangement-canvas').boundingBox();
  if (canvas !== null)
    await page.mouse.move(canvas.x + canvas.width * 0.6, canvas.y + canvas.height - 12);
}

/**
 * ⛔ **The guard's ears**: console errors, page errors and every IPC call with
 * whether it was refused. ▶ Tauri 2 posts each command to
 * `http://ipc.localhost/<command>` and says a refusal in a
 * `Tauri-Response: error` header, with a 200.
 */
export function listen(win) {
  const errors = [];
  const calls = [];
  win.on('console', (message) => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`);
  });
  win.on('pageerror', (error) => errors.push(`page: ${String(error)}`));
  const commandOf = (url) =>
    decodeURIComponent(url.split('ipc.localhost/')[1]?.split('?')[0] ?? '');
  win.on('response', async (response) => {
    const url = response.url();
    if (!url.includes('ipc.localhost/') || response.request().method() !== 'POST') return;
    const headers = await response.allHeaders().catch(() => ({}));
    const ok = response.status() < 400 && headers['tauri-response'] !== 'error';
    const body = await response.text().catch(() => '');
    calls.push({ command: commandOf(url), ok, status: response.status(), body });
  });
  win.on('requestfailed', (request) => {
    if (!request.url().includes('ipc.localhost/')) return;
    const why = request.failure()?.errorText ?? 'failed';
    calls.push({ command: commandOf(request.url()), ok: false, status: 0, body: why });
  });
  return { errors, calls };
}

/** The guard's two lines: nothing said in red, and nothing refused on the wire. */
export function guardLines(check, { errors, calls }, refusalsExpected = () => false) {
  // ⚠ One short line each: a React warning is a page of text.
  const brief = (text) => text.replace(/\s+/g, ' ').slice(0, 160);
  check(
    'no console error and no uncaught page error',
    errors.length === 0,
    errors.length === 0 ? '' : `${errors.length}: ${errors.slice(0, 4).map(brief).join(' | ')}`,
  );
  const failed = calls.filter((call) => !call.ok && !refusalsExpected(call));
  check(
    `no failed IPC call (${calls.length} on the wire)`,
    failed.length === 0,
    failed
      .slice(0, 5)
      .map((call) => `${call.command}: ${call.body.slice(0, 120)}`)
      .join(' | '),
  );
}

/**
 * ⛔ **The first run, answered**: the splash hands over, the EULA is read to
 * its end and agreed, the update question answered *No* (the answer that
 * contacts nothing), and the window maximised. Answers what is still over the
 * window, by test id.
 */
export async function firstRun(win, bootMs) {
  const splash = win
    .context()
    .pages()
    .find((candidate) => candidate.url().includes('splash'));
  if (splash !== undefined) await splash.waitForEvent('close', { timeout: 30_000 }).catch(() => {});
  await win.waitForSelector('[data-testid="eula"], [data-testid="transport-play"]', {
    timeout: bootMs,
  });
  if ((await win.getByTestId('eula').count()) > 0) {
    await win.getByTestId('eula-text').evaluate((body) => {
      body.scrollTop = body.scrollHeight;
    });
    await win.waitForFunction(
      () => globalThis.document.querySelector('[data-testid="eula-agree"]')?.disabled === false,
      null,
      { timeout: 10_000 },
    );
    await win.getByTestId('eula-agree').click();
  }
  await win.waitForSelector('[data-testid="transport-play"]', { timeout: bootMs });
  const updates = win.getByTestId('update-consent-no');
  if (
    await updates
      .waitFor({ state: 'visible', timeout: 5000 })
      .then(() => true)
      .catch(() => false)
  ) {
    await updates.click();
    await win.getByTestId('update-consent').waitFor({ state: 'detached', timeout: 5000 });
  }
  await maximise(win);
  await win.waitForTimeout(1500);
  return win.evaluate(() =>
    [...globalThis.document.querySelectorAll('.wavelyne-modal-scrim')].map(
      (scrim) => scrim.getAttribute('data-testid') ?? scrim.className,
    ),
  );
}
