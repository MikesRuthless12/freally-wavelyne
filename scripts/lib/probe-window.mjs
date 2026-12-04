/**
 * ⛔ **What every phase's release-window probe needs, once** — the scratch
 * profile, the fixture, the first run, the guard's ears and the owner's own
 * folders measured before and after.
 *
 * ▶ Written for `probe-m2.mjs` (Phase M2, 2026-10-30) from `probe-m1.mjs`'s
 * own helpers; `probe-m1.mjs` keeps its copies as the record of the run that
 * closed M1. A later probe imports these rather than copying them a third time.
 *
 * ▶ `probe-m3.mjs` (Phase M3, 2026-10-31) added the rest below the first run:
 * `probe-m2.mjs`'s menu, region, theme and `drawn` helpers, moved here with
 * their behaviour unchanged (`probe-m2.mjs` keeps its copies as the record of
 * the run that closed M2); the arrangement's own reveal, select and open of a
 * track's clip, which a project of more tracks than fit on screen needs; and
 * three pure measures — a percentile, a run of frames, and how much of a
 * picture changed — with their tests in `scripts/probe-window.test.mjs`.
 * Round three of its closeout review added two pure verdicts there too: the
 * audio thread's over a measurement (`audioKept`, F3P-5) and an audition's
 * answer (`heardTheTrack`, F3P-2).
 *
 * ▶ Its sections (10) to (12), the Pattern Rack, pattern mode and the knob
 * (TASK-387B, 387C, 387D, 2026-10-31), added the pure verdicts at the end:
 * `glyphInline`, `stepsLanded`, `shapeIs`, `placedAt`, `undone`, `openedPart`,
 * `loopedInside`, `ringWalked`, `backWhereItWas`, `refusedFor` and
 * `knobArtLoaded`, each held against the vacuous pass in the same test file.
 *
 * ▶ Its first run in the 0.9.0 release window (2026-10-31) added what a
 * producer's pointer needs there: where a press on a track's header lands
 * (`headerGround`), whether a control is within the pointer's reach
 * (`pressable`, `interceptorOf`), what of a surface is on screen (`clipBox`),
 * how a row is brought beside the timeline and on screen (`revealPlan`),
 * whether a surface is drawn inside its own box (`drawnWithin`), whether the
 * timeline's wheel kept the ruler (`wheelKeptRuler`), and a stand in a few
 * words (`standSaid`, moved here from the probe).
 *
 * ▶ `probe-m5.mjs` (Phases M5 and M6, 425.5b, 2026-11-04) added what a probe of
 * several windows and several launches needs: one set of ears over every page
 * (`listen`'s second argument), the score bridge asked as the page asks it
 * (`askBridge`) and its refusals found on the wire (`bridgeRefusals`); the
 * panel windows Rust has made, moved here from `probe-m4.mjs` (`panelWindows`,
 * `windowOf`, `placeOf`; it keeps its copies as the record of the run that
 * closed M4); whether a window came back where it was (`samePlace`), whether a
 * live face moved (`faceMoved`), whether a process is still there
 * (`processAlive`), and a relaunch's offer of the last session answered
 * (`answerRecovery`). Its audio read-back is `probe-audio.mjs`'s.
 */

import { execFileSync, spawnSync } from 'node:child_process';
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
import { decodePng } from './png.mjs';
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

/** Waits `ms`. */
export const pause = (ms) => new Promise((settle) => setTimeout(settle, ms));

/** Reads `read()` until `done` says yes or `timeout` passes; answers the last value read. */
export async function poll(read, done, timeout = 10_000) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await read();
    if (done(value) || Date.now() > deadline) return value;
    await pause(200);
  }
}

/** An attribute of a test id, or `null` where nothing carries it — never the locator's 30 s wait. */
export async function attribute(win, testId, name) {
  const target = win.getByTestId(testId).first();
  return (await target.count()) === 0 ? null : target.getAttribute(name);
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

/**
 * ⛔ **The app's own page, not the splash and not a page still blank.** ⚠ At
 * launch the splash's page is `about:blank` before it navigates, and taken
 * for the main window it closed under the probe's first wait (the 0.9.0
 * release window, 2026-10-31).
 */
export function isMainWindowUrl(url) {
  return /^(https?|tauri):\/\//.test(url) && !url.includes('splash');
}

/** ⛔ The main window, not the splash: both are pages of one WebView2 browser. */
export async function mainWindow(page, bootMs) {
  const context = page.context();
  const deadline = Date.now() + bootMs;
  for (;;) {
    const main = context.pages().find((candidate) => isMainWindowUrl(candidate.url()));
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

/**
 * A neutral place for the pointer: the empty ground low on the part of the
 * arrangement on screen. ⚠ Not the canvas's own box: with the stage open the
 * region shows a sliver of it, and the box's foot lay over the editor (the
 * 0.9.0 release window, 2026-10-31).
 */
export async function parkPointer(page) {
  const ground = clipBox(await shownBoxes(page, '[data-testid="arrangement-canvas"]'));
  if (ground !== null) {
    await page.mouse.move(
      ground.x + ground.width * 0.6,
      ground.y + Math.max(ground.height / 2, ground.height - 12),
    );
  }
}

/**
 * ⛔ **The guard's ears**: console errors, page errors and every IPC call with
 * whether it was refused. ▶ Tauri 2 posts each command to
 * `http://ipc.localhost/<command>` and says a refusal in a
 * `Tauri-Response: error` header, with a 200.
 *
 * ⚠ `asked` is every command as it leaves, `calls` each as it is answered,
 * with `askedAt` — its place in `asked` (`-1` unknown). A probe that wants the
 * answer to the NEWEST ask of a command waits until the two agree, then takes
 * it by that place ([`newestAsked`]), not by when it answered (F3P-2, round
 * three — an audition still rendering has no call yet, and one overtaken can
 * answer after the one that overtook it).
 *
 * ▶ `ears`, when given, is another page's: this page's errors and calls are
 * added to the same three lists, so one guard hears every window and a place in
 * `asked` is a place across all of them (`probe-m5.mjs`, whose Final check and
 * Mixer are windows of their own). Each call keeps what it `sent` too, so a
 * score bridge answer can be told by its command ([`bridgeCommandOf`]).
 */
export function listen(win, ears = { errors: [], calls: [], asked: [] }) {
  const { errors, calls, asked } = ears;
  /** Each IPC request's place in `asked`. */
  const places = new WeakMap();
  win.on('console', (message) => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`);
  });
  win.on('pageerror', (error) => errors.push(`page: ${String(error)}`));
  const commandOf = (url) =>
    decodeURIComponent(url.split('ipc.localhost/')[1]?.split('?')[0] ?? '');
  win.on('request', (request) => {
    if (request.url().includes('ipc.localhost/') && request.method() === 'POST') {
      places.set(request, asked.length);
      asked.push(commandOf(request.url()));
    }
  });
  win.on('response', async (response) => {
    const url = response.url();
    const request = response.request();
    if (!url.includes('ipc.localhost/') || request.method() !== 'POST') return;
    const askedAt = places.get(request) ?? -1;
    const headers = await response.allHeaders().catch(() => ({}));
    const ok = response.status() < 400 && headers['tauri-response'] !== 'error';
    const body = await response.text().catch(() => '');
    const sent = sentOf(request);
    calls.push({ command: commandOf(url), ok, status: response.status(), body, askedAt, sent });
  });
  win.on('requestfailed', (request) => {
    if (!request.url().includes('ipc.localhost/')) return;
    const why = request.failure()?.errorText ?? 'failed';
    const askedAt = places.get(request) ?? -1;
    const sent = sentOf(request);
    calls.push({
      command: commandOf(request.url()),
      ok: false,
      status: 0,
      body: why,
      askedAt,
      sent,
    });
  });
  return ears;
}

/**
 * What a call sent, as text — its first 4 KiB, or `''` — so a probe can tell
 * which of the score bridge's commands an answer answers ([`bridgeCommandOf`]).
 */
function sentOf(request) {
  try {
    return (request.postData() ?? '').slice(0, 4096);
  } catch {
    return '';
  }
}

/**
 * The score bridge's command a `score` call record carried (`{ body: "{ id,
 * command, args }" }`, `src/score/lib/ipc.ts`' envelope), or `null` for a call
 * that sent none.
 */
export function bridgeCommandOf(call) {
  try {
    const outer = JSON.parse(call?.sent ?? '');
    const inner = typeof outer?.body === 'string' ? JSON.parse(outer.body) : null;
    return typeof inner?.command === 'string' ? inner.command : null;
  } catch {
    return null;
  }
}

/**
 * The answered call to `command` that was ASKED last — by its place in
 * [`listen`]'s `asked`, never by when it answered — or `null` for none. ⚠ Of
 * calls whose place is unknown, the last answered.
 */
export function newestAsked(calls, command) {
  let newest = null;
  for (const call of calls) {
    if (call.command !== command) continue;
    if (newest === null || (call.askedAt ?? -1) >= (newest.askedAt ?? -1)) newest = call;
  }
  return newest;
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

/**
 * ⛔ **When Windows says a process started**, in milliseconds since the epoch,
 * or `null` where it cannot be asked. ▶ The cold start is timed from here, not
 * from the probe's own clock before the launch: `driveShippedApp` lists the
 * running processes first, and that is not the application's time.
 */
export function processStart(pid) {
  if (process.platform !== 'win32') return null;
  try {
    const said = execFileSync(
      'powershell',
      [
        '-NoProfile',
        '-Command',
        `[DateTimeOffset]::new((Get-Process -Id ${Number(pid)}).StartTime).ToUnixTimeMilliseconds()`,
      ],
      { encoding: 'utf8' },
    );
    const at = Number(said.trim());
    return Number.isFinite(at) && at > 0 ? at : null;
  } catch {
    return null;
  }
}

/** True once `locator` is in `state` within `timeout`, false otherwise — never a throw. */
export function shows(locator, state = 'visible', timeout = 10_000) {
  return locator
    .waitFor({ state, timeout })
    .then(() => true)
    .catch(() => false);
}

/**
 * The element a Playwright click error says "intercepts pointer events" — the
 * last one it names, its terminal colours taken off — or `null` where nothing
 * covered the control.
 */
export function interceptorOf(message) {
  // ⚠ Each colour code is the escape character and `[…m` after it.
  const plain = String(message ?? '')
    .split('\u001b')
    .map((part, at) => (at === 0 ? part : part.replace(/^\[[0-9;]*m/, '')))
    .join('');
  const named = [...plain.matchAll(/-\s+(<.*?>.*?)\s+intercepts pointer events/g)];
  return named.length === 0 ? null : named[named.length - 1][1];
}

/**
 * ⛔ **Whether the pointer can press `locator` where it is drawn** — Playwright's
 * own actionability and hit-target checks, run as a TRIAL click: scrolled into
 * view as any click is, and nothing pressed. Answers `{ ok, why }`, `why`
 * saying what covers the control where something does.
 *
 * ▶ A covered control used to be found by a real click's 30 s wait, which
 * threw and ended the run (PACK's ✕ under the pack's own heading, the 0.9.0
 * release window, 2026-10-31). ⛔ Never a forced press: a control the pointer
 * cannot reach is a finding.
 */
export async function pressable(locator, timeout = 5000) {
  try {
    await locator.click({ trial: true, timeout });
    return { ok: true, why: '' };
  } catch (error) {
    const message = String(error?.message ?? error);
    const cover = interceptorOf(message);
    return {
      ok: false,
      why:
        cover === null
          ? message.split('\n')[0]
          : `out of the pointer's reach: ${cover} intercepts pointer events`,
    };
  }
}

/**
 * ⛔⛔ **WHETHER A WHEEL OVER THE TIMELINE SCROLLED ITS TRACKS AND KEPT ITS
 * RULER** — `before` and `after` the notch: `tracks`, the arrangement's own
 * scroll (its headers' offset, px); `ruler`, the ruler's box (`{ top, bottom }`);
 * and `clip`, the part of the arrangement's region on screen.
 *
 * ▶ `Arrangement.tsx`: the rows *"are offset by the scroll rather than scrolled
 * natively — one scroll position for the whole surface"*, so the ruler and the
 * toolbar above it never move. ⛔ The 0.9.0 release window (2026-10-31), the
 * stage open: one notch scrolled the tracks 120 px and the region 120 px with
 * them, and the ruler left the screen. ⚠ No track scrolled, or a ruler not on
 * screen to begin with, is never a pass.
 */
export function wheelKeptRuler({ before, after }) {
  if (before === null || before === undefined || after === null || after === undefined) {
    return { ok: false, why: 'nothing measured' };
  }
  const onScreen = ({ ruler, clip }) =>
    ruler.top >= clip.top - 1 && ruler.bottom <= clip.bottom + 1;
  if (!onScreen(before)) {
    return {
      ok: false,
      why: `the ruler was not on screen before the wheel (its top ${Math.round(before.ruler.top)}, the region's ${Math.round(before.clip.top)})`,
    };
  }
  const scrolled = after.tracks - before.tracks;
  if (scrolled === 0) return { ok: false, why: 'the wheel scrolled no track' };
  const moved = after.ruler.top - before.ruler.top;
  if (Math.abs(moved) > 1 || !onScreen(after)) {
    return {
      ok: false,
      why:
        `the tracks scrolled ${Math.round(scrolled)} px and the region with them: the ruler moved ` +
        `${Math.round(Math.abs(moved))} px (its top ${Math.round(before.ruler.top)} → ${Math.round(after.ruler.top)}), ` +
        `${onScreen(after) ? 'still on screen' : `off the screen (the region's top ${Math.round(after.clip.top)})`}`,
    };
  }
  return { ok: true, why: `the tracks scrolled ${Math.round(scrolled)} px, the ruler held` };
}

/**
 * ⛔ **Whether a surface is drawn inside its own box** — `outer` its box and
 * `parts` its direct children (`{ name, box }`): it has height, and every part
 * lies inside it. Answers `{ ok, why }`.
 *
 * ▶ A surface squeezed to nothing still paints what it holds, over whatever
 * lies below it: the drum grid opened 0 px tall in the 260 px editor, its
 * toolbar and rows over the automation and take lanes, which kept theirs (the
 * 0.9.0 release window, 2026-10-31). ⚠ No surface or no parts is never a pass.
 */
export function drawnWithin(outer, parts) {
  if (outer === null || outer === undefined) return { ok: false, why: 'not on the page' };
  if (!Array.isArray(parts) || parts.length === 0)
    return { ok: false, why: 'nothing in it to judge' };
  const inside = ({ x, y, width, height }) =>
    y >= outer.y - 1 &&
    y + height <= outer.y + outer.height + 1 &&
    x >= outer.x - 1 &&
    x + width <= outer.x + outer.width + 1;
  const spilled = parts.filter((part) => !inside(part.box));
  const tall = `${Math.round(outer.height)} px tall`;
  if (outer.height > 0 && spilled.length === 0) {
    return { ok: true, why: `${tall}, its ${parts.length} parts inside it` };
  }
  return {
    ok: false,
    why: `${tall}, ${spilled.length} of its ${parts.length} parts painted outside it: ${spilled
      .map(
        (part) => `${part.name} (${Math.round(part.box.height)} px at ${Math.round(part.box.y)})`,
      )
      .join(', ')}`,
  };
}

/**
 * ⛔ **Which card's panel the device rack has open**, from the rack's cards and
 * panel in document order (their test ids, `device-card-<id>` and
 * `device-panel-<type>`): a panel is drawn under the card it belongs to, one at
 * a time (`DeviceRack.tsx`), so it is the card just before it. `null` for none.
 *
 * ▶ A stock device's *Open* closes its panel when it is already open, so a
 * probe that pressed it again shut the face it came for (the 0.9.0 release
 * window, run 11).
 */
export function openPanelCard(testIds) {
  let card = null;
  for (const id of testIds) {
    if (id.startsWith('device-card-')) card = id.slice('device-card-'.length);
    else if (id.startsWith('device-panel-')) return card;
  }
  return null;
}

/** Opens a top-level menu and presses one of its items. */
export async function fromMenu(win, menu, item) {
  await win.getByTestId(`${menu}-menu-button`).click();
  await win.getByTestId(item).click();
}

/** Opens a region if its titlebar key says it is closed. */
export async function openPanel(win, id) {
  const key = win.getByTestId(`panel-button-${id}`);
  if ((await key.count()) === 0) return;
  if ((await key.getAttribute('aria-pressed')) !== 'true') await key.click();
}

/** Closes a region if its titlebar key says it is open. */
export async function closePanel(win, id) {
  const key = win.getByTestId(`panel-button-${id}`);
  if ((await key.count()) === 0) return;
  if ((await key.getAttribute('aria-pressed')) === 'true') await key.click();
}

/** Is an element with this test id on the page and drawn with a size? */
export function drawn(win, testId) {
  return win.evaluate((id) => {
    const el = globalThis.document.querySelector(`[data-testid="${id}"]`);
    if (el === null) return false;
    const box = el.getBoundingClientRect();
    return box.width > 0 && box.height > 0;
  }, testId);
}

/** ⛔ Sets the theme through Settings, as a producer does, and waits for it to land. */
export async function setTheme(win, theme) {
  await win.getByTestId('panel-button-settings').click();
  await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
  // ⚠ The theme is on Settings ▸ Appearance, not the pane Settings opens on.
  await win.getByTestId('settings-tab-appearance').click();
  await win.getByTestId('settings-theme').selectOption(theme);
  await win.waitForFunction(
    (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
    theme,
    { timeout: 5000 },
  );
  // ⛔ OK, never Escape (found 2026-11-17): Settings saves nothing until Apply or OK, and Escape
  // is a Cancel that puts the theme back. A theme already worn stages nothing, and OK just closes.
  await win.getByTestId('settings-ok').click({ timeout: 5000 });
  await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
}

/**
 * The part of a box that every box around it shows: the intersection of
 * `boxes` (`{ x, y, width, height }`), or `null` where they do not meet or
 * there are none.
 */
export function clipBox(boxes) {
  if (!Array.isArray(boxes) || boxes.length === 0) return null;
  const left = Math.max(...boxes.map((box) => box.x));
  const top = Math.max(...boxes.map((box) => box.y));
  const right = Math.min(...boxes.map((box) => box.x + box.width));
  const bottom = Math.min(...boxes.map((box) => box.y + box.height));
  if (right <= left || bottom <= top) return null;
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/**
 * The boxes that bound what of `selector`'s element is on screen: its own,
 * every ancestor's that clips its overflow, and the window's — `clipBox`'s
 * input — or `null` where it is not on the page.
 */
function shownBoxes(page, selector) {
  return page.evaluate((selector) => {
    const element = globalThis.document.querySelector(selector);
    if (element === null) return null;
    const box = (rect) => ({ x: rect.x, y: rect.y, width: rect.width, height: rect.height });
    const boxes = [box(element.getBoundingClientRect())];
    for (let at = element.parentElement; at !== null; at = at.parentElement) {
      const style = globalThis.getComputedStyle(at);
      if (style.overflowX !== 'visible' || style.overflowY !== 'visible') {
        boxes.push(box(at.getBoundingClientRect()));
      }
    }
    boxes.push({ x: 0, y: 0, width: globalThis.innerWidth, height: globalThis.innerHeight });
    return boxes;
  }, selector);
}

/**
 * ⛔⛔ **HOW A POINT OF A TRACK'S ROW IS BROUGHT BESIDE THE TIMELINE AND ON
 * SCREEN** — `header` the row's header box (`null` where it is not drawn),
 * `aim` how far down the header the point is (its middle unless said),
 * `canvas` the timeline's whole box, `clip` the part of the headers column on
 * screen ([`clipBox`], `null` for none), and `below` whether a row not drawn
 * lies below those that are. Answers `{ shown: true }`; a wheel over the
 * timeline, `{ over: 'timeline', wheel }` (pixels, down positive); `{ scroll:
 * 'tracks' }`, the tracks brought into the region by its own scroll; or `null`
 * with no timeline on the page.
 *
 * ▶ Two conditions, each moved by one gesture. **Beside the timeline**: the
 * point on the canvas, which the arrangement scrolls itself — the wheel
 * (`wheel.ts`, over the timeline or the headers alike), all a row needs while
 * the region holds the tracks. **On screen**: the point inside the part of the
 * column that shows — which with the stage open is a 64 px floor in a region
 * shorter than the arrangement, scrolled by the region's own scrollbar.
 *
 * ⛔ The 0.9.0 release window, 2026-10-31: run 5's column was every track tall,
 * so a row 800 px below the region passed as shown; run 10 held the
 * arrangement to its region, and the wheel no longer scrolls the region at all.
 * ⚠ Each wheel is the whole way to the timeline's middle.
 */
export function revealPlan({ header, aim, canvas, clip, below = true }) {
  if (canvas === null || canvas === undefined) return null;
  if (clip === null || clip === undefined) return { scroll: 'tracks' };
  if (header === null || header === undefined) {
    return { over: 'timeline', wheel: below ? 60 : -60 };
  }
  const point = header.y + (aim ?? header.height / 2);
  const along = point - canvas.y;
  const onCanvas = Math.min(16, canvas.height / 4);
  if (along < onCanvas || along > canvas.height - onCanvas) {
    const wheel = Math.round(along - canvas.height / 2);
    return { over: 'timeline', wheel: wheel === 0 ? Math.sign(along) * 10 : wheel };
  }
  const onScreen = Math.min(16, clip.height / 4);
  if (point < clip.y + onScreen || point > clip.y + clip.height - onScreen) {
    return { scroll: 'tracks' };
  }
  return { shown: true };
}

/**
 * ⛔⛔ **BRINGS A POINT OF `track`'S ROW BESIDE THE TIMELINE AND ON SCREEN**, as
 * a producer does ([`revealPlan`]): the wheel over the timeline, and the
 * region's own scroll where the region is shorter than the arrangement. `aim`
 * is `middle` (the row's middle, where its clip is double-clicked) or `name`
 * (the header's name line, where it is pressed).
 *
 * ⚠ The headers are virtualised (`Arrangement.tsx`): a track scrolled out of
 * view has no element at all, so a probe that asks for its header by test id
 * finds nothing, and the project's order says which way to turn for it. ⛔ On
 * screen is judged against every box that clips the column, never the column
 * alone. ⚠ A region scroll that moves nothing ends the reveal, rather than
 * asking again. Answers whether the point is beside the timeline and on screen.
 */
export async function revealTrack(page, track, { aim = 'middle' } = {}) {
  const { arrangement } = await invoke(page, 'arrangement_state');
  const order = arrangement.tracks.map((each) => each.id);
  const want = order.indexOf(track);
  if (want < 0) return false;
  let scrolledFor = null;
  for (let tries = 0; tries < 60; tries += 1) {
    const column = await shownBoxes(page, '[data-testid="arrangement-headers"]');
    const timeline = await shownBoxes(page, '[data-testid="arrangement-canvas"]');
    if (column === null || timeline === null) return false;
    const where = await page.evaluate(
      ({ id, aim }) => {
        const doc = globalThis.document;
        const header = doc.querySelector(`[data-testid="track-header-${id}"]`);
        const ids = [...doc.querySelectorAll('[data-testid^="track-header-"]')].map((each) =>
          each.getAttribute('data-testid').slice('track-header-'.length),
        );
        if (header === null) return { header: null, aim: null, ids };
        const { x, y, width, height } = header.getBoundingClientRect();
        const line = header.querySelector('.wavelyne-track-line')?.getBoundingClientRect();
        return {
          header: { x, y, width, height },
          aim: aim === 'name' && line !== undefined ? line.y + line.height / 2 - y : height / 2,
          ids,
        };
      },
      { id: track, aim },
    );
    const seen = where.ids.map((id) => order.indexOf(id)).filter((at) => at >= 0);
    const plan = revealPlan({
      header: where.header,
      aim: where.aim ?? undefined,
      canvas: timeline[0],
      clip: clipBox(column),
      below: seen.length === 0 || want > Math.max(...seen),
    });
    if (plan === null) return false;
    if (plan.shown) return true;
    const ground = plan.over === 'timeline' ? clipBox(timeline) : null;
    if (ground === null) {
      // ⚠ The region's own scroll, as its scrollbar gives it: the tracks' row
      // brought into view. Once for a place, never twice.
      const at = JSON.stringify(timeline[0]);
      if (scrolledFor === at) return false;
      scrolledFor = at;
      await page.getByTestId('arrangement-headers').scrollIntoViewIfNeeded();
      continue;
    }
    await page.mouse.move(ground.x + ground.width / 2, ground.y + ground.height / 2);
    await page.mouse.wheel(0, plan.wheel);
    await page.waitForTimeout(80);
  }
  return false;
}

/**
 * ⛔⛔ **WHERE A PRESS ON A TRACK'S HEADER LANDS ON THE HEADER ITSELF**: the
 * middle of its name line's empty stretch (`.wavelyne-region-fill`, between
 * the kind word and the drag handle), as an offset into the header — or
 * `null` where that stretch has no room or nothing was measured. `header`,
 * `line` and `fill` are boxes (`{ x, y, width, height }`).
 *
 * ▶ Away from the name (a double press there renames), from the M / S / R
 * keys on the second line and from the drag handle. ⛔ **And never the
 * header's corner**: the File Explorer's splitter is 24 px of hit target over
 * 6 px of hairline, its negative margin reaching 9 px into the arrangement, so
 * a press at (4, 4) landed on the splitter (the 0.9.0 release window,
 * 2026-10-31). ⚠ The stretch is an empty span in a centred row, so it has no
 * height: the press takes its height from the name line.
 */
export function headerGround({ header, line, fill }) {
  if ([header, line, fill].some((box) => box === null || box === undefined)) return null;
  const left = Math.max(fill.x, header.x);
  const right = Math.min(fill.x + fill.width, header.x + header.width);
  const top = Math.max(line.y, header.y);
  const bottom = Math.min(line.y + line.height, header.y + header.height);
  // ⚠ Room for a press: a few pixels clear either side of the point.
  if (right - left < 8 || bottom - top < 8) return null;
  return { x: (left + right) / 2 - header.x, y: (top + bottom) / 2 - header.y };
}

/**
 * ⛔ **Selects `track` as a producer does: its header pressed**, scrolled into
 * view first, on the header's own ground ([`headerGround`]). Answers whether
 * the header then says it is selected — `false` where the header has no ground
 * to press.
 */
export async function selectTrack(page, track) {
  if (!(await revealTrack(page, track, { aim: 'name' }))) return false;
  const header = page.getByTestId(`track-header-${track}`);
  const ground = headerGround(
    await header.evaluate((element) => {
      const box = (part) => {
        if (part === null) return null;
        const { x, y, width, height } = part.getBoundingClientRect();
        return { x, y, width, height };
      };
      return {
        header: box(element),
        line: box(element.querySelector('.wavelyne-track-line')),
        fill: box(element.querySelector('.wavelyne-region-fill')),
      };
    }),
  );
  if (ground === null) return false;
  await header.click({ position: ground });
  return page
    .waitForFunction(
      (id) =>
        globalThis.document
          .querySelector(`[data-testid="track-header-${id}"]`)
          ?.getAttribute('data-selected') === 'true',
      track,
      { timeout: 5000 },
    )
    .then(() => true)
    .catch(() => false);
}

/**
 * ⛔ **Double-clicks the first clip on `track` until `ready` shows** — the
 * producer's way into a clip's editor (`Timeline.tsx`'s `onDoubleClick`). The
 * arrangement is one canvas, so a few points along the track's row find the
 * clip whatever the zoom, as [`openClipMenu`] does. Answers whether `ready`
 * appeared.
 */
export async function openClip(page, track, ready) {
  if (!(await revealTrack(page, track))) return false;
  const header = await page.getByTestId(`track-header-${track}`).boundingBox();
  const canvas = await page.getByTestId('arrangement-canvas').boundingBox();
  if (header === null || canvas === null) return false;
  const y = header.y + header.height / 2;
  for (const dx of [40, 80, 140, 220]) {
    await page.mouse.dblclick(canvas.x + dx, y);
    const shown = await page
      .locator(ready)
      .first()
      .waitFor({ state: 'visible', timeout: 3000 })
      .then(() => true)
      .catch(() => false);
    if (shown) return true;
  }
  return false;
}

/**
 * The `p`th percentile of `values` by nearest rank: the smallest value with at
 * least `p` % of them at or below it. `NaN` for none.
 */
export function percentile(values, p) {
  if (values.length === 0) return Number.NaN;
  const sorted = [...values].sort((a, b) => a - b);
  const rank = Math.ceil((p / 100) * sorted.length);
  return sorted[Math.min(sorted.length, Math.max(1, rank)) - 1];
}

/**
 * ⛔ **A run of frames, from the `requestAnimationFrame` timestamps that began
 * them**: how many, over how long, the mean and median rate, and the slow end —
 * the 95th-percentile frame time and the 5th-percentile rate it is (the PRD's
 * *"≥ 50 fps at the 5th percentile"*), and the longest frame. `null` for fewer
 * than two timestamps, which is no frame at all.
 */
export function frameStats(times) {
  const intervals = [];
  for (let at = 1; at < times.length; at += 1) intervals.push(times[at] - times[at - 1]);
  if (intervals.length === 0) return null;
  const seconds = (times[times.length - 1] - times[0]) / 1000;
  const medianMs = percentile(intervals, 50);
  const p95Ms = percentile(intervals, 95);
  return {
    frames: intervals.length,
    seconds,
    meanFps: intervals.length / seconds,
    medianFps: 1000 / medianMs,
    p5Fps: 1000 / p95Ms,
    medianMs,
    p95Ms,
    longestMs: Math.max(...intervals),
  };
}

/**
 * ⛔ **The audio thread's own time per block, over several of `audio_status`'s
 * `load` readings** (G-1, M3's closeout): each reading is one window — about a
 * second of audio — of `{ meanUs, peakUs, budgetUs, blocks, late }`, absent
 * before the first window or while no stream runs. Answers the windows
 * counted, their blocks and late blocks summed, the mean weighted by blocks,
 * the longest block, the block's budget, and the mean and the peak as shares
 * of it. `null` when no reading had a window.
 *
 * ⚠ A window read twice (the same five numbers, one after the other) is
 * counted once, so a poll that came round early never doubles a late block.
 */
export function loadStats(readings) {
  const windows = [];
  for (const load of readings) {
    if (load === null || load === undefined || !(load.blocks > 0)) continue;
    const last = windows[windows.length - 1];
    const again =
      last !== undefined &&
      ['meanUs', 'peakUs', 'budgetUs', 'blocks', 'late'].every((key) => last[key] === load[key]);
    if (!again) windows.push(load);
  }
  if (windows.length === 0) return null;
  const blocks = windows.reduce((sum, load) => sum + load.blocks, 0);
  const meanUs = windows.reduce((sum, load) => sum + load.meanUs * load.blocks, 0) / blocks;
  const peakUs = Math.max(...windows.map((load) => load.peakUs));
  const budgetUs = Math.max(...windows.map((load) => load.budgetUs));
  return {
    windows: windows.length,
    blocks,
    late: windows.reduce((sum, load) => sum + load.late, 0),
    meanUs,
    peakUs,
    budgetUs,
    meanShare: budgetUs > 0 ? meanUs / budgetUs : Number.NaN,
    peakShare: budgetUs > 0 ? peakUs / budgetUs : Number.NaN,
  };
}

/** ⚠ How many of `audio_status`'s one-second windows a measurement must hold. */
export const MIN_LOAD_WINDOWS = 3;

/**
 * ⛔⛔ **THE AUDIO THREAD'S TWO VERDICTS OVER ONE MEASUREMENT** — `before` and
 * `after` are `audio_status` either side of it, `load` is [`loadStats`] over
 * the readings between. Answers whether the stream `ranThrough` (and `why`
 * not), whether the `load` held — no late block, the mean under `meanShare` of
 * the block — the new `xruns` (`null` when nothing was measured), and whether
 * the thread kept time (`timeKept`: none new).
 *
 * ⛔ **Both only over a stream that ran the WHOLE measurement** — F3P-5, M3's
 * closeout round three (2026-10-31). ▶ A stream running at the start and any
 * one window was enough: one that died after its first second passed both,
 * its one window under budget and no new xrun from a stream no longer counting
 * them. ⚠ So it runs at the end too, and at least `minWindows` windows were
 * measured.
 */
export function audioKept({ before, after, load, meanShare, minWindows = MIN_LOAD_WINDOWS }) {
  const windows = load?.windows ?? 0;
  const why =
    before?.running !== true
      ? 'no audio device is open'
      : after?.running !== true
        ? 'the stream stopped during the measurement'
        : windows < minWindows
          ? `${windows} of ${minWindows} one-second windows measured: the stream did not run throughout`
          : '';
  const ranThrough = why === '' && load !== null && load !== undefined;
  const xruns = ranThrough ? (after.xruns ?? 0) - (before.xruns ?? 0) : null;
  return {
    ranThrough,
    why,
    load: ranThrough && load.late === 0 && load.meanShare < meanShare,
    xruns,
    timeKept: ranThrough && xruns === 0,
  };
}

/**
 * ⛔⛔ **WHETHER A `preview_on_track` CALL ON THE WIRE PLAYED THE TRACK'S OWN
 * NOTES** — a [`listen`] call record, or `null` for none asked. Answers `ok`
 * and `why`, a sentence either way.
 *
 * ⛔ **The answer must carry the music** — F3P-2, M3's closeout round three
 * (2026-10-31). ▶ The probe passed on the call not being refused, and since
 * F2P-1 an overtaken audition answers `{ stale: true }` and *"nothing to
 * play"* answers `null`, both with a 200: a click that sounded nothing passed
 * as heard. ⚠ Heard is a `MidiPreview`: `seconds` over 0 and notes in its
 * `shape`.
 */
export function heardTheTrack(call) {
  if (call === null || call === undefined) {
    return { ok: false, why: 'preview_on_track was never asked' };
  }
  const body = String(call.body ?? '');
  if (call.ok !== true) return { ok: false, why: `refused: ${body.slice(0, 120)}` };
  let answer;
  try {
    answer = JSON.parse(body);
  } catch {
    return { ok: false, why: `not an answer: ${body.slice(0, 120)}` };
  }
  if (answer === null) return { ok: false, why: 'null: nothing to play' };
  if (answer?.stale === true) {
    return { ok: false, why: 'overtaken ({ stale: true }): a newer audition owns the voice' };
  }
  const notes = answer?.shape?.notes;
  if (!(answer?.seconds > 0) || !Array.isArray(notes) || notes.length === 0) {
    return { ok: false, why: `no music in it: ${body.slice(0, 120)}` };
  }
  return {
    ok: true,
    why: `${notes.length} note${notes.length === 1 ? '' : 's'} over ${answer.seconds.toFixed(2)} s`,
  };
}

/**
 * ⛔ **The auditions since a click**: how many of `command` were asked from
 * place `from` in [`listen`]'s `asked` on, and the answers to THOSE.
 *
 * ⛔⛔ **One set, counted twice** — R5C-11, M3's closeout round five
 * (2026-10-31). ▶ The answers were every one since the click, so the hover's
 * render — asked before the click, answering after it — made the counts agree
 * before the click's own audition had answered, and the wait settled on it.
 * ⚠ An answer is the click's when it was ASKED at or after `from` (`askedAt`);
 * one whose place is unknown is nobody's.
 */
export function auditionsSince(ears, from, command) {
  return {
    asked: ears.asked.slice(from).filter((each) => each === command).length,
    answered: ears.calls.filter((call) => call.command === command && (call.askedAt ?? -1) >= from),
  };
}

/**
 * ⛔ **Whether the click's audition was heard**, once the wait for it is over:
 * the newest answer, as [`heardTheTrack`] judges it.
 *
 * ⛔ **And a wait that never settled is a failure** — R5C-11. ▶ The poll gave
 * back what it last read when its time ran out, and the answers it had were
 * judged as though the wait were over: a click still rendering passed or failed
 * on whatever had come in.
 */
export function auditionHeard(settled, answered, command) {
  if (!settled) {
    return {
      ok: false,
      why: `the audition did not settle: ${answered.length} answered, more still out`,
    };
  }
  return heardTheTrack(newestAsked(answered, command));
}

/**
 * ⛔ **How much of a picture changed between two PNG screenshots**: the
 * fraction of pixels whose red, green or blue moved by more than `threshold`
 * of 255. ⚠ A threshold, so the compositor's own dither and a scaled edge
 * read as still; and pictures of two sizes are wholly different (1).
 */
export function changedFraction(before, after, threshold = 24) {
  const a = decodePng(before);
  const b = decodePng(after);
  if (a.width !== b.width || a.height !== b.height) return 1;
  let changed = 0;
  for (let at = 0; at < a.data.length; at += 4) {
    const moved = Math.max(
      Math.abs(a.data[at] - b.data[at]),
      Math.abs(a.data[at + 1] - b.data[at + 1]),
      Math.abs(a.data[at + 2] - b.data[at + 2]),
    );
    if (moved > threshold) changed += 1;
  }
  return changed / (a.width * a.height);
}

/**
 * A stand in a few words, for a check's name or its detail: the bridge's
 * answer (`stage_get`'s `stand`, a guitar's asset and model on its `card`) or
 * what the probe expects of one (a guitar's `asset` on it directly), `no
 * answer` for none. ⚠ The expectation used to be said through the answer's
 * shape, so every guitar's check was named "guitar/undefined on undefined"
 * (the 0.9.0 release window, 2026-10-31).
 */
export function standSaid(stand) {
  if (stand === null || stand === undefined) return 'no answer';
  if (stand.kind === 'piano') return `piano/${stand.piano}`;
  if (stand.kind === 'guitar') {
    return stand.card === undefined
      ? `guitar/${stand.asset}`
      : `guitar/${stand.card.asset} on ${stand.card.model}`;
  }
  return stand.kind;
}

// ── TASK-387B, 387C, 387D: the Pattern Rack, pattern mode and the knob ────

/** A box in whole pixels, for a sentence. */
const said = (box) =>
  `${Math.round(box.width)}×${Math.round(box.height)} at (${Math.round(box.x)}, ${Math.round(box.y)})`;

/**
 * ⛔⛔ **WHETHER A KEY'S GLYPH SITS BESIDE ITS WORDS, ON ONE LINE** — TASK-387B
 * (owner, 2026-10-31: *"the "New Pattern" button … has the glyph above the "New
 * Pattern" text"*). `glyph` is the svg's box and `words` the label's own text's
 * (`{ x, y, width, height }`), or `null` for none drawn.
 *
 * ⚠ One line is the two boxes sharing at least half the shorter one's height;
 * beside is neither drawn over the other across — before the words or after
 * them, so a right-to-left label holds too. ⛔ No glyph, no words, or a box of
 * no size is nothing to judge, never a pass.
 */
export function glyphInline(glyph, words) {
  const sized = (box) => box !== null && box !== undefined && box.width > 0 && box.height > 0;
  if (!sized(glyph)) return { ok: false, why: 'no glyph drawn on the key' };
  if (!sized(words)) return { ok: false, why: 'no words drawn on the key' };
  const shared =
    Math.min(glyph.y + glyph.height, words.y + words.height) - Math.max(glyph.y, words.y);
  const boxes = `the glyph ${said(glyph)}, the words ${said(words)}`;
  if (shared < Math.min(glyph.height, words.height) / 2) {
    const where = glyph.y + glyph.height / 2 < words.y ? 'above' : 'below';
    return { ok: false, why: `the glyph sits ${where} the words, on a line of its own: ${boxes}` };
  }
  const beside = glyph.x + glyph.width <= words.x + 1 || glyph.x >= words.x + words.width - 1;
  if (!beside) return { ok: false, why: `the glyph is drawn over the words: ${boxes}` };
  return { ok: true, why: boxes };
}

/**
 * ⛔ **WHETHER THE STEPS CLICKED ARE THE PART'S NOTES** — TASK-387B: `notes` as
 * the backend's own `pattern_rack` answers the row's part (`steps.notes`), and
 * what was asked: the step `pitch`, `stepTicks` a step, and the `steps` clicked.
 *
 * ⛔ Exactly one note on each step asked for — R5C-5's double press added the
 * same note twice — and none anywhere else. ⚠ So it is for a part that held
 * only these: a fresh one. No read, or no steps asked for, is never a pass.
 */
export function stepsLanded(notes, { pitch, stepTicks, steps }) {
  if (!Array.isArray(notes)) return { ok: false, why: 'no steps read back' };
  if (!(stepTicks > 0) || steps.length === 0) return { ok: false, why: 'no steps asked for' };
  const on = (note, step) => note.startTick === step * stepTicks && note.pitch === pitch;
  const problems = [];
  for (const step of steps) {
    const found = notes.filter((note) => on(note, step)).length;
    if (found === 0) problems.push(`step ${step + 1} did not land`);
    else if (found > 1)
      problems.push(`step ${step + 1} was written ${found === 2 ? 'twice' : `${found} times`}`);
  }
  const stray = notes.filter((note) => !steps.some((step) => on(note, step)));
  if (stray.length > 0) {
    problems.push(
      `${stray.length} note(s) not asked for: ${stray
        .slice(0, 4)
        .map((note) => `${note.pitch} at ${note.startTick}`)
        .join(', ')}`,
    );
  }
  return problems.length === 0
    ? { ok: true, why: `${steps.length} steps at pitch ${pitch}, ${stepTicks} ticks a step` }
    : { ok: false, why: problems.join('; ') };
}

/**
 * ⛔ **WHETHER A PATTERN IS SO MANY BARS ON SO FINE A GRID** — TASK-387B's
 * Bars and Grid, every number the backend answers for them: `bars` and `grid`
 * taken, the length `bars` × `barTicks`, a step a `grid`th of a whole note at
 * `ppq`, and the steps a row draws that length over that step. ⚠ Bars taken
 * and the pattern not made longer is a failure — the parts resize with it.
 */
export function shapeIs(shape, { bars, grid, barTicks, ppq }) {
  if (shape === null || shape === undefined) return { ok: false, why: 'no pattern read back' };
  const stepTicks = (ppq * 4) / grid;
  const lengthTicks = bars * barTicks;
  const steps = Math.ceil(lengthTicks / stepTicks);
  const wrong = [];
  if (shape.bars !== bars) wrong.push(`bars ${shape.bars}, not ${bars}`);
  if (shape.grid !== grid) wrong.push(`grid 1/${shape.grid}, not 1/${grid}`);
  if (shape.lengthTicks !== lengthTicks) {
    wrong.push(`length ${shape.lengthTicks} ticks, not ${lengthTicks}`);
  }
  if (shape.stepTicks !== stepTicks)
    wrong.push(`a step ${shape.stepTicks} ticks, not ${stepTicks}`);
  if (shape.steps !== steps) wrong.push(`${shape.steps} steps a row, not ${steps}`);
  return wrong.length === 0
    ? { ok: true, why: `${bars} bar(s) of 1/${grid}: ${steps} steps of ${stepTicks} ticks` }
    : { ok: false, why: wrong.join('; ') };
}

/**
 * ⛔⛔ **WHICH ROWS' PARTS WERE PLACED AT `at`** — TASK-387B's *Place* and
 * *Place pattern*. `rows` are `{ track, part }`; `before` and `after` are
 * `arrangement_clips`' answers either side (`{ id, trackId, sourceId,
 * startTick }`).
 *
 * ⛔ A row is placed when exactly one clip NEW since `before` sits on its track
 * at `at` and plays its part — the source itself, so the placement is a
 * reference and not a copy. ⚠ No rows, or a row with no part, is never a pass.
 */
export function placedAt({ rows, before, after, at }) {
  if (rows.length === 0) return { ok: false, placed: [], missing: [], why: 'no rows to place' };
  const had = new Set(before.map((clip) => clip.id));
  const placed = [];
  const missing = [];
  for (const row of rows) {
    const found = after.filter(
      (clip) =>
        !had.has(clip.id) &&
        row.part !== null &&
        row.part !== undefined &&
        clip.trackId === row.track &&
        clip.sourceId === row.part &&
        clip.startTick === at,
    );
    (found.length === 1 ? placed : missing).push(row.track);
  }
  return {
    ok: missing.length === 0,
    placed,
    missing,
    why:
      missing.length === 0
        ? `${placed.length} row(s) at tick ${at}, each its part`
        : `${missing.length} of ${rows.length} row(s) not placed at tick ${at}, as their part: ${missing.join(', ')}`,
  };
}

/**
 * ⛔⛔ **WHETHER ONE UNDO TOOK A PLACEMENT BACK, AND ONLY IT** — `placed` is
 * [`placedAt`]'s verdict on the placement, `before` the clips before it and
 * `after` the clips after the undo.
 *
 * ⛔ Exactly the clips there were: a clip still there is a placement of more
 * than one undo step, and one gone took the song's own. ⛔ Nothing placed is
 * nothing undone — the same clips either side is never a pass on its own.
 */
export function undone({ placed, before, after }) {
  if (placed?.ok !== true) return { ok: false, why: 'nothing was placed to take back' };
  const was = new Set(before.map((clip) => clip.id));
  const now = new Set(after.map((clip) => clip.id));
  const still = after.filter((clip) => !was.has(clip.id));
  const gone = before.filter((clip) => !now.has(clip.id));
  const problems = [];
  if (still.length > 0) {
    problems.push(
      `${still.length} placed clip(s) still there, on ${[...new Set(still.map((clip) => clip.trackId))].join(', ')}`,
    );
  }
  if (gone.length > 0) problems.push(`${gone.length} clip(s) from before gone too`);
  return problems.length === 0
    ? {
        ok: true,
        why: `${placed.placed.length} placement(s) taken back, ${before.length} clips as they were`,
      }
    : { ok: false, why: problems.join('; ') };
}

/**
 * ⛔ **WHETHER A ROW'S *EDIT* OPENED ITS PART** — TASK-387B: what the editor
 * region showed `before` and `after` the press (`{ kind, name }`, kind `roll`,
 * `drums`, `audio`, `rack` or `none`), and the part's `name`.
 *
 * ⛔ The piano roll, on that part, where it was not before: the part already
 * open is a press that cannot be told from nothing. No name to look for is
 * never a pass.
 */
export function openedPart({ before, after, name }) {
  if (typeof name !== 'string' || name === '')
    return { ok: false, why: 'no part name to look for' };
  if (after?.kind !== 'roll') {
    return { ok: false, why: `the editor shows ${after?.kind ?? 'nothing'}, not the piano roll` };
  }
  if (after.name !== name) {
    return { ok: false, why: `the roll is on "${after.name}", not the part "${name}"` };
  }
  if (before?.kind === 'roll' && before.name === name) {
    return { ok: false, why: `"${name}" was already open: the press cannot be told from nothing` };
  }
  return {
    ok: true,
    why: `the piano roll on "${name}", where the editor showed ${before?.kind ?? 'nothing'}`,
  };
}

/**
 * ⛔⛔ **WHETHER THE PLAYHEAD LOOPED INSIDE THE PATTERN** — TASK-387C: `ticks`
 * are the engine's playhead (`audio_status`'s `position`, in ticks) over a run
 * of snapshots while *Pattern* plays, and `lengthTicks` the pattern's length.
 *
 * ⛔ Every snapshot inside `[0, lengthTicks)`, the playhead moving, and round at
 * least once (a snapshot behind the one before it). ⚠ Answers the wraps it
 * counted. Too few snapshots, one with no playhead, or no length is never a
 * pass.
 */
export function loopedInside(ticks, lengthTicks, minSnapshots = 5) {
  const fail = (why) => ({ ok: false, wraps: 0, why });
  if (!(lengthTicks > 0)) return fail('no pattern length to stay inside');
  if (ticks.length < minSnapshots) return fail(`${ticks.length} of ${minSnapshots} snapshots read`);
  if (!ticks.every(Number.isFinite)) return fail('a snapshot with no playhead');
  const outside = ticks.filter((tick) => tick < 0 || tick >= lengthTicks);
  if (outside.length > 0) {
    return fail(
      `the playhead left the pattern: ${outside.length} of ${ticks.length} snapshots outside 0–${lengthTicks} (as far as ${Math.round(Math.max(...outside))})`,
    );
  }
  if (new Set(ticks).size < 2) return fail(`the playhead never moved from ${Math.round(ticks[0])}`);
  let wraps = 0;
  for (let at = 1; at < ticks.length; at += 1) if (ticks[at] < ticks[at - 1]) wraps += 1;
  if (wraps === 0) return fail(`the playhead never came round in ${ticks.length} snapshots`);
  return {
    ok: true,
    wraps,
    why: `${ticks.length} snapshots inside 0–${lengthTicks}, round ${wraps} time(s)`,
  };
}

/**
 * ⛔ **WHETHER THE RACK'S PLAYHEAD RING WALKED ITS STEPS** — TASK-387C: each
 * snapshot is the rack's `data-playing` and its `--rack-step`, as written, and
 * `steps` how many a row draws.
 *
 * ⛔ The ring drawn in every snapshot, on a step of the pattern, and on two
 * steps at least. ⚠ An empty `--rack-step` is no step — never step 0. Too few
 * snapshots is never a pass.
 */
export function ringWalked(snapshots, steps, minSnapshots = 3) {
  if (snapshots.length < minSnapshots) {
    return { ok: false, why: `${snapshots.length} of ${minSnapshots} snapshots read` };
  }
  const idle = snapshots.filter((snapshot) => snapshot.playing !== 'true');
  if (idle.length > 0) {
    return { ok: false, why: `${idle.length} of ${snapshots.length} snapshots with no ring drawn` };
  }
  const at = snapshots.map(({ step }) =>
    step === null || step === undefined || String(step).trim() === '' ? Number.NaN : Number(step),
  );
  const off = at.filter((step) => !Number.isInteger(step) || step < 0 || step >= steps);
  if (off.length > 0) {
    return { ok: false, why: `${off.length} snapshot(s) with the ring on no step of the ${steps}` };
  }
  const walked = new Set(at);
  if (walked.size < 2) return { ok: false, why: `the ring stood still on step ${at[0] + 1}` };
  return { ok: true, why: `${walked.size} steps of ${steps} over ${snapshots.length} snapshots` };
}

/**
 * ⛔ **WHETHER *SONG* GAVE THE SONG'S PLAYHEAD BACK** — TASK-387C: `songAt`
 * where the song had it before *Pattern*, `after` where it is now, `loopEnd`
 * the pattern's length — all in the transport's subticks.
 *
 * ⛔ Exactly where it was — and a place pattern mode could never have left it
 * at: a song's playhead inside the pattern cannot be told from staying, so it
 * is never a pass. No reading or no length is never a pass either.
 */
export function backWhereItWas({ songAt, after, loopEnd }) {
  if (!Number.isFinite(songAt) || !Number.isFinite(after)) {
    return { ok: false, why: 'no playhead read' };
  }
  if (!(loopEnd > 0)) return { ok: false, why: 'no pattern length' };
  if (songAt < loopEnd) {
    return {
      ok: false,
      why: `the song's playhead (${songAt}) was inside the pattern (to ${loopEnd}): a return cannot be told from staying`,
    };
  }
  if (after !== songAt)
    return { ok: false, why: `the playhead is at ${after}, the song's was ${songAt}` };
  return { ok: true, why: `back at ${songAt}, past the pattern's ${loopEnd}` };
}

/**
 * ⛔ **WHETHER A COMMAND WAS REFUSED FOR THE REASON ASKED** — a [`listen`] call
 * record, or `null` for none asked, and the words the refusal must carry.
 *
 * ⛔ Taken is a failure, and so is a refusal for another reason — Record in
 * pattern mode refused because *"nothing is armed"* says nothing about pattern
 * mode. Never asked is never a pass.
 */
export function refusedFor(call, phrase) {
  if (call === null || call === undefined) return { ok: false, why: 'it was never asked' };
  const body = String(call.body ?? '');
  if (call.ok === true) return { ok: false, why: `taken, not refused: ${body.slice(0, 120)}` };
  if (!body.includes(phrase)) {
    return { ok: false, why: `refused for another reason: ${body.slice(0, 120)}` };
  }
  return { ok: true, why: `refused: ${body.slice(0, 160)}` };
}

/** The knob's two layers a producer reads: the cap's atlas and the pointer. */
const KNOB_LAYERS = ['knob_atlas', 'knob_pointer'];

/**
 * ⛔⛔ **WHETHER THE KNOB'S ART LOADED ON EVERY SURFACE** — TASK-387D. Each
 * surface is `{ name, knobs, layers }`, `layers` each `{ layer, url, width }`:
 * the url its computed background resolved to and the natural width it
 * decoded at (0 for none). `responses` are the knob files' answers seen on the
 * wire (`{ url, status }`), which a cached file may not have.
 *
 * ⛔ On every surface a knob, and its atlas and pointer resolved to `theme`'s
 * own file and decoded; and no request for a knob file answered with an error.
 * No surface is never a pass.
 */
export function knobArtLoaded({ theme, surfaces, responses, layers = KNOB_LAYERS }) {
  if (surfaces.length === 0) return { ok: false, why: 'no surface measured' };
  const name = (url) => url.split('?')[0].split('/').slice(-2).join('/');
  const problems = [];
  for (const surface of surfaces) {
    if (!(surface.knobs > 0)) {
      problems.push(`${surface.name}: no knob drawn`);
      continue;
    }
    for (const layer of layers) {
      const found = surface.layers.find((each) => each.layer === layer);
      if (found === undefined || typeof found.url !== 'string' || found.url === '') {
        problems.push(`${surface.name}: ${layer} not resolved`);
      } else if (!found.url.includes(`/${theme}/${layer}.`)) {
        problems.push(`${surface.name}: ${layer} is ${name(found.url)}, not the ${theme} theme's`);
      } else if (!(found.width > 0)) {
        problems.push(`${surface.name}: ${name(found.url)} did not load (natural width 0)`);
      }
    }
  }
  for (const response of responses) {
    if (layers.some((layer) => response.url.includes(`/${layer}.`)) && response.status >= 400) {
      problems.push(`${name(response.url)} answered ${response.status}`);
    }
  }
  return problems.length === 0
    ? {
        ok: true,
        why: surfaces
          .map(
            (surface) =>
              `${surface.name}: ${surface.knobs} knobs, ${surface.layers.map((each) => `${name(each.url)} ${each.width} px`).join(', ')}`,
          )
          .join('; '),
      }
    : { ok: false, why: problems.join('; ') };
}

// ── Phases M5 and M6 (425.5b): several windows, several launches ──────────

/** The score bridge's request ids, from where the page's own can never reach. */
let bridgeAsked = 0;

/**
 * ⛔ **Asks Handscore's bridge, through its one `score` command, as
 * `src/score/lib/ipc.ts` does** — and answers its `ok`, or throws its refusal
 * as a sentence. ⚠ A command with no arguments is sent with no `args`: the
 * bridge reads an empty object as arguments it does not take (`ipc.ts`). ⛔ The
 * bridge's own commands go through here, never `invoke`: they are not Tauri
 * commands (M4's first runs, 398.5b).
 */
export async function askBridge(page, command, args) {
  bridgeAsked += 1;
  const id = 900_000 + bridgeAsked;
  const body = JSON.stringify(args === undefined ? { id, command } : { id, command, args });
  const answer = await invoke(page, 'score', { body });
  if (answer?.error) throw new Error(`${command} refused: ${JSON.stringify(answer.error)}`);
  return answer?.ok;
}

/**
 * ⛔⛔ **THE BRIDGE'S REFUSALS, FOUND ON THE WIRE** — every `score` call in
 * [`listen`]'s `calls` whose answer is `{ error }`, less those `excused` says
 * the probe asked for. Answers `{ call, refusal }` each.
 *
 * ▶ The bridge never rejects: a refusal arrives as an answer, with a 200 and no
 * error header (`src-tauri/src/score.rs`), so the guard's failed-IPC line cannot
 * see one — a lesson refused by the page itself would pass as green. ⚠ A body
 * that is not JSON is not a refusal here; the IPC line judges that call.
 */
export function bridgeRefusals(calls, excused = () => false) {
  const found = [];
  for (const call of calls) {
    if (call.command !== 'score' || call.ok !== true) continue;
    let answer;
    try {
      answer = JSON.parse(call.body);
    } catch {
      continue;
    }
    if (answer !== null && typeof answer === 'object' && answer.error && !excused(call, answer)) {
      found.push({ call, refusal: answer.error });
    }
  }
  return found;
}

/**
 * ⛔ **The panel windows Rust has made**: each page that is a panel's own
 * window (TASK-398B), with its region, whether its page says it shows, and its
 * place. ⚠ Every Tauri window is a page of one WebView2, and WebView2 keeps a
 * hidden window's page `visible`: whether one is showing is its titlebar key's
 * light in the main window (Rust's panel mask), never `visible` here (M4,
 * 398.5b). Moved from `probe-m4.mjs`.
 */
export async function panelWindows(win) {
  const out = [];
  for (const candidate of win.context().pages()) {
    if (candidate === win) continue;
    const seen = await candidate
      .evaluate(() => {
        const shell = globalThis.document.querySelector('[data-testid="panel-window"]');
        const region = shell?.querySelector('[data-testid^="region-"]');
        return {
          region: region?.getAttribute('data-testid')?.slice('region-'.length) ?? null,
          visible: globalThis.document.visibilityState === 'visible',
          x: globalThis.screenX,
          y: globalThis.screenY,
          width: globalThis.outerWidth,
          height: globalThis.outerHeight,
        };
      })
      .catch(() => null);
    if (seen?.region) out.push({ page: candidate, ...seen });
  }
  return out;
}

/** The panel window of region `id`, or `null` where Rust has made none. */
export const windowOf = async (win, id) =>
  (await panelWindows(win)).find((each) => each.region === id) ?? null;

/** A window's place on the screen, in CSS pixels. */
export const placeOf = (page) =>
  page.evaluate(() => ({
    x: globalThis.screenX,
    y: globalThis.screenY,
    width: globalThis.outerWidth,
    height: globalThis.outerHeight,
  }));

/**
 * ⛔ **WHETHER A WINDOW CAME BACK WHERE IT WAS** — TASK-408A: `was` its place
 * at the quit and `now` after the relaunch (`{ x, y, width, height }`), each
 * within `slack` pixels. ⚠ Nothing read either side is never a pass.
 */
export function samePlace(was, now, slack = 4) {
  if (was === null || was === undefined) {
    return { ok: false, why: 'its place at the quit was not read' };
  }
  if (now === null || now === undefined) return { ok: false, why: 'it did not come back' };
  const off = ['x', 'y', 'width', 'height'].filter(
    (key) => !(Math.abs((now[key] ?? NaN) - (was[key] ?? NaN)) <= slack),
  );
  const said = (place) => `${place.width}×${place.height} at (${place.x}, ${place.y})`;
  return off.length === 0
    ? { ok: true, why: `${said(now)}, as left` }
    : { ok: false, why: `left ${said(was)}, back ${said(now)} (${off.join(', ')} moved)` };
}

/**
 * ⛔ **WHETHER A LIVE FACE MOVED** — TASK-414: `snapshots` are what a shown
 * face drew (its paths, read one after another while the song plays), and it
 * moved when at least `distinct` of them differ. ⚠ A face not drawn (`null`),
 * or drawn empty, is no reading; too few is never a pass, and one picture read
 * ten times is a face standing still.
 */
export function faceMoved(snapshots, distinct = 3) {
  const drawn = snapshots.filter((each) => typeof each === 'string' && each !== '');
  if (drawn.length < distinct) {
    return { ok: false, why: `${drawn.length} of ${snapshots.length} readings drew anything` };
  }
  const seen = new Set(drawn).size;
  return seen >= distinct
    ? { ok: true, why: `${seen} different pictures in ${drawn.length} readings` }
    : { ok: false, why: `${seen} picture(s) in ${drawn.length} readings: it stood still` };
}

/**
 * Whether process `pid` is still there. ▶ Signal 0 asks without touching it,
 * on Windows too; a process another user owns answers `EPERM`, which is there.
 */
export function processAlive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === 'EPERM';
  }
}

/**
 * ⛔ **A relaunch's offer of the last session, answered *Discard***, if it
 * comes within `timeout`. Answers whether it was there. ▶ A quit with unsaved
 * work flushes its journal and the next launch offers it back (`main.rs`'s
 * exit, `FileMenu.tsx`' `recovery-offer`); a probe's scratch session is
 * nobody's to keep.
 */
export async function answerRecovery(win, timeout = 5000) {
  const offer = win.getByTestId('recovery-offer');
  if (!(await shows(offer, 'visible', timeout))) return false;
  await win.getByTestId('recovery-discard').click();
  await shows(offer, 'detached', 10_000);
  return true;
}
