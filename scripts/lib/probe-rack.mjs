/**
 * ⛔ **THE DEVICE RACK, FOR A FEATURE PROBE** — what every probe of a rack card or a device's
 * face does first, written once: a track made with a stock device on it, the Editor found
 * wherever it is, the rack shown with the device's card on it, its panel opened.
 *
 * ▶ `devices-instrument-picture.mjs` wrote these for itself (TASK-679C, the instruments' note);
 * the probes of every other card's picture and of the look's faces (TASK-990 to 992) need the
 * same four steps, and three copies of them would be three places for one fix.
 *
 * ⚠ Every step drives the real window of the release app over CDP (`probe-window.mjs`), and
 * answers what it found or `null`: a probe says which step failed, never a timeout's stack.
 */
import { invoke, poll, selectTrack, shows, windowOf } from './probe-window.mjs';

/**
 * Stock device `type` added to `track` (at its chain's end, or at `at`). Answers its rack card.
 * ⚠ Throws when it does not land: a probe of a card with no card has nothing to say.
 */
export async function addDevice(win, track, type, at) {
  const before = new Set(
    (await invoke(win, 'device_rack', { track })).cards.map((card) => card.id),
  );
  await invoke(win, 'device_add', { track, uid: type, at: at ?? before.size });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  const card = rack.cards.find((each) => !before.has(each.id));
  if (card === undefined) throw new Error(`${type} did not land`);
  return card;
}

/** A track of `kind` named `name`. Answers its id. */
export async function addTrack(win, kind, name) {
  const seam = await invoke(win, 'mixer_add_track', { kind, name });
  const made = seam.arrangement.tracks.filter((each) => each.name === name).at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  return made.id;
}

/** A track of `kind` named `name` with stock device `type` on it: `{ track, device, card }`. */
export async function trackWith(win, kind, name, type) {
  const track = await addTrack(win, kind, name);
  const card = await addDevice(win, track, type);
  return { track, device: card.id, card };
}

/** Wherever the Editor is: its own window, or docked in the main one. `null` if it will not open. */
export async function editorPage(win) {
  const find = async () => {
    const own = await windowOf(win, 'editor');
    if (own !== null) return own.page;
    const docked = win.getByTestId('region-editor');
    return (await docked.count()) > 0 && (await docked.first().isVisible()) ? win : null;
  };
  const already = await find();
  if (already !== null) return already;
  for (let press = 0; press < 3; press += 1) {
    await win
      .getByTestId('panel-button-editor')
      .click({ timeout: 10_000 })
      .catch(() => {});
    const page = await poll(find, (each) => each !== null, press === 0 ? 25_000 : 12_000);
    if (page !== null) return page;
  }
  return null;
}

/**
 * `track` selected, by its header: the probes' `selectTrack`, and where that finds no ground to
 * press, a few places on the header itself until it says it is selected. Answers whether it is.
 */
async function trackSelected(win, track) {
  if ((await selectTrack(win, track).catch(() => false)) === true) return true;
  const head = win.getByTestId(`track-header-${track}`);
  await head.scrollIntoViewIfNeeded().catch(() => {});
  const box = await head.boundingBox().catch(() => null);
  if (box === null) return false;
  for (const [x, y] of [
    [0.5, 0.12],
    [0.25, 0.9],
    [0.9, 0.5],
    [0.05, 0.5],
  ]) {
    await head
      .click({ position: { x: box.width * x, y: box.height * y }, timeout: 5_000 })
      .catch(() => {});
    if ((await head.getAttribute('data-selected').catch(() => null)) === 'true') return true;
  }
  return false;
}

/**
 * The rack `page` shows, expanded (its own *Expand*, as a producer presses it). Answers whether it
 * is.
 *
 * ⛔ **A rack of more than four devices draws collapsed** (`COLLAPSE_ABOVE`), and a collapsed card
 * is Ableton's small card (the owner, 2026-11-17): its head, its picture, its main knobs and its
 * acts. Its *Sidechain from*, its latency and its notes wait for the rack to be expanded; a probe
 * of any of those expands it first.
 */
export async function rackExpanded(page) {
  const rack = page.getByTestId('device-rack');
  if ((await rack.getAttribute('data-collapsed').catch(() => null)) !== 'true') return true;
  await page
    .getByTestId('rack-collapse')
    .click({ timeout: 10_000 })
    .catch(() => {});
  const state = await poll(
    () => rack.getAttribute('data-collapsed').catch(() => null),
    (each) => each !== 'true',
    5_000,
  );
  return state !== 'true';
}

/**
 * The rack of `track` shown, and `device`'s card on it. Answers the page, or `null`.
 *
 * ⛔ **Selected again once the Editor is open** (found by the release pass of 2026-11-17): the
 * Editor opens as a window of its own, and a window that opens after the track was selected
 * missed the selection, its rack saying *Select a track to see its devices*. Every probe that
 * opened a card on a fresh profile failed there, whatever it was about.
 *
 * ⚠ The rack as it stands, folded or not: a folded card keeps its picture, its main knobs and its
 * acts. `rackExpanded` for what a fold puts away.
 */
export async function cardShown(win, track, device) {
  await trackSelected(win, track);
  const page = await editorPage(win);
  if (page === null) return null;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click({ timeout: 10_000 }).catch(() => {});
  const card = page.getByTestId(`device-card-${device}`);
  if (await shows(card, 'visible', 5_000)) return page;
  await trackSelected(win, track);
  return (await shows(card, 'visible', 20_000)) ? page : null;
}

/**
 * `device`'s panel opened under its card (the card's own *Open*), on the rack `page` shows.
 * Answers whether the panel of `type` is there.
 *
 * ⚠ A folded card keeps its Open (the owner, 2026-11-17: Ableton's small card keeps its title
 * bar's buttons), so the rack is pressed as it stands.
 */
export async function panelOpened(page, device, type) {
  const panel = page.getByTestId(`device-panel-${type}`);
  if (await shows(panel, 'visible', 3_000)) return true;
  // ⚠ Twice, its Open brought into view first: on a long rack (nineteen note devices) the card
  // stands far along it.
  const open = page.getByTestId(`device-open-${device}`);
  for (let press = 0; press < 2; press += 1) {
    await open.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await open.click({ timeout: 10_000 }).catch(() => {});
    if (await shows(panel, 'visible', 15_000)) return true;
  }
  return false;
}

/**
 * ⛔ Every control of `ids` found on the face `page` shows, walking the detail: each tab of the
 * rail (where there is one), each kind and each unit of a run. Answers the ids never found.
 * ⚠ Written for `devices-no-plain-grid.mjs`; here since `devices-rack-fold.mjs` walks every face.
 */
export async function missingControls(page, type, ids, { walk = true } = {}) {
  const wanted = new Set(ids);
  const sweep = async () => {
    for (const id of [...wanted]) {
      // ⚠ A synced time's sync is on its dial as the link toggle (`param-<time>-sync`) while
      // the time is free, and as its division (`param-<sync>`) once it is synced.
      // ⚠ An older face's control wears its face's name (`<face>-param-<id>`) or its cell's
      // `data-control` (found 2026-11-17: the EQ's and the Transient Shaper's main knobs).
      const found =
        (await page.getByTestId(`param-${id}`).count()) > 0 ||
        (await page.locator(`[data-testid^="param-"][data-testid$="-${id}"]`).count()) > 0 ||
        (await page.locator(`[data-testid$="-param-${id}"]`).count()) > 0 ||
        (await page.locator(`[data-control="${id}"]`).count()) > 0;
      if (found) wanted.delete(id);
    }
  };
  const units = async () => {
    const pickers = page.locator(`[data-testid^="${type}-"][data-testid$="-units"]`);
    for (let at = 0; at < (await pickers.count()); at += 1) {
      const picker = pickers.nth(at);
      const kinds = picker.locator(
        `[data-testid$="-kind"] [role="radio"], [data-testid$="-kind"] button`,
      );
      const kindCount = Math.max(1, await kinds.count());
      for (let kind = 0; kind < kindCount; kind += 1) {
        if ((await kinds.count()) > 0)
          await kinds
            .nth(kind)
            .click({ timeout: 5_000 })
            .catch(() => {});
        const count = Number((await picker.getAttribute('data-count')) ?? '1');
        const unit = picker.locator('[data-testid$="-unit"]');
        for (let number = 1; number <= count; number += 1) {
          // ⚠ A row of caps (eight units or fewer) or a dropdown (more): both take the number.
          const cap = unit.locator(`[role="radio"]`).nth(number - 1);
          if ((await cap.count()) > 0) await cap.click({ timeout: 5_000 }).catch(() => {});
          else
            await unit
              .locator('select')
              .selectOption(String(number))
              .catch(() => {});
          await sweep();
        }
      }
    }
  };
  await sweep();
  // ⚠ Only what the face shows as it opens, when asked not to walk.
  if (!walk) return [...wanted];
  const tabs = page.locator(`[data-testid="${type}-tabs"] [role="tab"]`);
  const tabCount = await tabs.count();
  if (tabCount === 0) await units();
  for (let tab = 0; tab < tabCount; tab += 1) {
    await tabs
      .nth(tab)
      .click({ timeout: 5_000 })
      .catch(() => {});
    await sweep();
    await units();
  }
  return [...wanted];
}
