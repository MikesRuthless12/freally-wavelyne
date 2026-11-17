// A feature probe (the owner, 2026-11-17: *"i want all the EULA forms to be uniform across my
// apps like in "Freally File Manager", not all different from one app to the other"*; *"im
// talking about how it looks for the EULA form"*): on the release app's first run, the agreement
// is the fleet's form (`src/eula-kit`, TASK-679N), and it works as Wavelyne's gate:
//
// - the kit's frame: the gate over the window, one panel at most 680 px wide, the title, the
//   agreement in its own box, the hint, Decline and I Agree;
// - no way past it: Escape leaves it where it is, and the application is not there behind it;
// - I Agree waits for the end of the agreement, and the hint says when it is reached;
// - Decline leaves the application inert and says so in the form's frame; *Read it again*
//   brings the agreement back;
// - I Agree records the agreement and the application is there;
// - Settings ▸ About reads it again in the same frame, with one Close and nothing to accept.
//
// Pictures of the form, the notice and the reading, both themes, are written beside the run.
// ⚠ Written 2026-11-17.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'eula');
const PROFILE = join(OUT, 'profile');
const PORT = 9403;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'shell-eula.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');

/** The agreement the stored preferences hold, or null. */
const agreed = async () => {
  const text = await invoke(win, 'preferences_read').catch(() => null);
  try {
    return JSON.parse(String(text ?? '{}')).eula ?? null;
  } catch {
    return null;
  }
};

/**
 * ⛔ **The application under the gate cannot be reached** (`App.tsx`: the agreement "covers the
 * window and the shortcut dispatcher below refuses to act"; the shell is drawn behind it). Play
 * is covered by the gate, a real click on it lands on the gate, and Space does not start the
 * transport. Answers `[ok, why]` for `check`.
 */
async function inert() {
  const play = win.getByTestId('transport-play');
  if ((await play.count()) === 0) return [true, 'the shell is not drawn'];
  const box = await play.first().boundingBox();
  if (box === null) return [true, 'Play has no box'];
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  const covered = await win.evaluate(
    ([px, py]) =>
      globalThis.document.elementFromPoint(px, py)?.closest('[data-testid="eula-gate"]') !== null,
    [x, y],
  );
  await win.mouse.click(x, y);
  await win.keyboard.press('Space');
  await win.waitForTimeout(600);
  const pressed = await play.first().getAttribute('aria-pressed');
  return [covered && pressed !== 'true', `covered ${covered}, Play pressed ${pressed}`];
}

/** A picture of the window in each theme (the tokens follow `data-theme`), then as it was. */
async function photograph(name) {
  const was = await win.evaluate(() => globalThis.document.documentElement.dataset.theme ?? '');
  for (const theme of ['dark', 'light']) {
    await win.evaluate((value) => {
      globalThis.document.documentElement.dataset.theme = value;
    }, theme);
    await win.waitForTimeout(300);
    await win.screenshot({ path: join(OUT, `${name}-${theme}.png`) });
  }
  await win.evaluate((value) => {
    globalThis.document.documentElement.dataset.theme = value;
  }, was);
}

try {
  const splash = win
    .context()
    .pages()
    .find((page) => page.url().includes('splash'));
  if (splash !== undefined) await splash.waitForEvent('close', { timeout: 30_000 }).catch(() => {});

  // ── The kit's frame ─────────────────────────────────────────────────────────────────────────
  check(
    'the agreement is asked on the first run',
    await shows(win.getByTestId('eula'), 'visible', 120_000),
  );
  const frame = await win.evaluate(() => {
    const panel = globalThis.document.querySelector('[data-testid="eula"]');
    const gate = panel?.closest('[data-testid="eula-gate"]');
    const style = panel ? globalThis.getComputedStyle(panel) : null;
    return {
      gate: gate !== null && gate !== undefined && gate.classList.contains('eula-gate'),
      panel: panel?.classList.contains('eula-panel') ?? false,
      role: panel?.getAttribute('role'),
      maxWidth: style?.maxWidth,
      width: panel?.getBoundingClientRect().width ?? 0,
      title: panel?.querySelector('.eula-title')?.textContent ?? '',
      box: panel?.querySelector('[data-testid="eula-text"].eula-text') !== null,
      drawn: panel?.querySelectorAll('.eula-text h1, .eula-text h2, .eula-text p').length ?? 0,
      hint: panel?.querySelector('[data-testid="eula-hint"]')?.textContent ?? '',
    };
  });
  check(
    "⛔ it is the fleet's form: the kit's gate and panel, a dialog",
    frame.gate && frame.panel && frame.role === 'dialog',
    JSON.stringify(frame),
  );
  check(
    '…one panel, 680 px at the widest',
    frame.maxWidth === '680px' && frame.width <= 680.5,
    `${frame.maxWidth} / ${frame.width}`,
  );
  check(
    '…its title, and the agreement drawn from its Markdown in a box of its own',
    frame.title.length > 0 && frame.box && frame.drawn > 3,
    `${frame.title} / ${frame.drawn}`,
  );
  check(
    '…Decline and I Agree at its foot',
    (await win.getByTestId('eula-decline').isVisible()) &&
      (await win.getByTestId('eula-agree').isVisible()),
  );
  await photograph('eula-form');

  // ── No way past it ──────────────────────────────────────────────────────────────────────────
  await win.keyboard.press('Escape');
  await win.waitForTimeout(500);
  check('⛔ Escape leaves it where it is', await win.getByTestId('eula').isVisible());
  // ── I Agree waits for the end ───────────────────────────────────────────────────────────────
  const scrolls = await win
    .getByTestId('eula-text')
    .evaluate((box) => box.scrollHeight > box.clientHeight + 24);
  if (scrolls)
    check(
      '⛔ I Agree waits while the end is not reached',
      await win.getByTestId('eula-agree').isDisabled(),
    );
  else console.log('note  the agreement fits its box at this size: I Agree is pressable at once');
  // ⚠ After that check: the Space this presses may scroll the agreement.
  check('⛔ the application behind it cannot be reached', ...(await inert()));

  // ── Decline, then read it again ─────────────────────────────────────────────────────────────
  await win.getByTestId('eula-decline').click({ timeout: 10_000 });
  check(
    '⛔ Decline says so in the form’s frame',
    await shows(win.getByTestId('eula-notice'), 'visible', 5_000),
  );
  check(
    '…the notice wears the kit’s gate and panel',
    await win.evaluate(() => {
      const notice = globalThis.document.querySelector('[data-testid="eula-notice"]');
      return Boolean(notice?.classList.contains('eula-panel') && notice.closest('.eula-gate'));
    }),
  );
  check('…and the application stays inert', ...(await inert()));
  check('…nothing is agreed', (await agreed()) === null);
  await photograph('eula-notice');
  await win.getByTestId('eula-notice-action').click({ timeout: 10_000 });
  check(
    'Read it again brings the agreement back',
    await shows(win.getByTestId('eula'), 'visible', 5_000),
  );

  // ── The end reached, then I Agree ───────────────────────────────────────────────────────────
  const hintBefore = await win.getByTestId('eula-hint').textContent();
  await win.getByTestId('eula-text').evaluate((box) => {
    box.scrollTop = box.scrollHeight;
  });
  const lit = await poll(
    () => win.getByTestId('eula-agree').isEnabled(),
    (enabled) => enabled,
    5_000,
  );
  check('⛔ at the end, I Agree lights', lit);
  const hintAfter = await win.getByTestId('eula-hint').textContent();
  if (scrolls)
    check(
      '…and the hint says the end is reached',
      hintAfter !== hintBefore,
      `${hintBefore} → ${hintAfter}`,
    );
  await win.getByTestId('eula-agree').click({ timeout: 10_000 });
  check(
    '⛔ I Agree lets the application in',
    await shows(win.getByTestId('transport-play'), 'visible', 30_000),
  );
  check('…the form is gone', await shows(win.getByTestId('eula-gate'), 'detached', 5_000));
  const record = await poll(agreed, (value) => value !== null, 8_000);
  check('⛔ …and the agreement is recorded', record !== null, JSON.stringify(record));

  // ── Read again from About ───────────────────────────────────────────────────────────────────
  const updates = win.getByTestId('update-consent-no');
  if (await shows(updates, 'visible', 5_000)) {
    await updates.click();
    await shows(win.getByTestId('update-consent'), 'detached', 5_000);
  }
  await win.getByTestId('panel-button-settings').click({ timeout: 10_000 });
  await shows(win.getByTestId('settings'), 'visible', 10_000);
  await win.getByTestId('settings-tab-about').click({ timeout: 10_000 });
  await win.getByTestId('about-view-agreement').click({ timeout: 10_000 });
  check('About reads the agreement again', await shows(win.getByTestId('eula'), 'visible', 5_000));
  check(
    '⛔ …in the same frame, with one Close and nothing to accept',
    (await win.getByTestId('eula-close').isVisible()) &&
      (await win.getByTestId('eula-agree').count()) === 0 &&
      (await win.getByTestId('eula-decline').count()) === 0,
  );
  await photograph('eula-review');
  await win.keyboard.press('Escape');
  check('…and Escape closes the reading', await shows(win.getByTestId('eula'), 'detached', 5_000));
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
