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

/** The rack of `track` shown, and `device`'s card on it. Answers the page, or `null`. */
export async function cardShown(win, track, device) {
  await selectTrack(win, track).catch(() => false);
  const page = await editorPage(win);
  if (page === null) return null;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click({ timeout: 10_000 }).catch(() => {});
  return (await shows(page.getByTestId(`device-card-${device}`), 'visible', 15_000)) ? page : null;
}

/**
 * `device`'s panel opened under its card (the card's own *Open*), on the rack `page` shows.
 * Answers whether the panel of `type` is there.
 */
export async function panelOpened(page, device, type) {
  const panel = page.getByTestId(`device-panel-${type}`);
  if (await shows(panel, 'visible', 1_000)) return true;
  await page
    .getByTestId(`device-open-${device}`)
    .click({ timeout: 10_000 })
    .catch(() => {});
  return shows(panel, 'visible', 15_000);
}
