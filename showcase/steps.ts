import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

import { type Locator, type Page, expect, test } from '@playwright/test';

import { headerGround } from '../scripts/lib/probe-window.mjs';
import { Camera, type Director, openApp } from './director';

/**
 * ⛔ **Wavelyne's gestures, written once for every tour** (TASK-679B) — the
 * way MIDI Master's `showcase/steps.ts` keeps its own, so the next change to the
 * way in has one place to land.
 *
 * ▶ **Each takes the hand or none.** With the `Director`, a gesture is filmed:
 * the hand glides, settles and presses. With `null` it is a setup step taken
 * off camera, before the camera rolls, by plain presses — still a producer's
 * presses on the real controls, never an IPC shortcut, so what the take shows
 * is what the app did.
 *
 * ▶ The window as `scripts/showcase.mjs` hands it over: the factory template's
 * four tracks (Vocal and Guitar, audio; Drums and Keys, MIDI; no devices, no
 * clips), the Pattern Rack docked over the arrangement, and the Explorer and
 * the Editor docked in.
 *
 * ⚠ Test ids, as the faces' builders reported them (2026-11-14), before their
 * branches were merged: a tour whose control is missing fails at that step and
 * names it, never films around it.
 */

type Hand = Director | null;
type Point = { x: number; y: number };

/** A press by the hand when it is filmed, a plain one when it is not. */
async function press(hand: Hand, target: Locator): Promise<void> {
  if (hand) await hand.click(target);
  else await target.click();
}

/** Text typed by the hand, or filled off camera. */
async function typeInto(page: Page, hand: Hand, field: Locator, text: string): Promise<void> {
  if (hand) {
    await hand.click(field);
    await page.keyboard.press('Control+A');
    await hand.type(text);
  } else {
    await field.fill(text);
  }
}

/** A drag along `points`: the hand's, or a plain one off camera. */
async function along(page: Page, hand: Hand, points: readonly Point[], ms = 1200): Promise<void> {
  if (hand) return hand.trace(points, ms);
  const [first, ...rest] = points;
  if (!first) return;
  await page.mouse.move(first.x, first.y);
  await page.mouse.down();
  for (const point of rest) await page.mouse.move(point.x, point.y, { steps: 8 });
  await page.mouse.up();
}

/** The middle of a box, or a point a share across and down it. */
export async function spot(target: Locator, sx = 0.5, sy = 0.5): Promise<Point> {
  await target.scrollIntoViewIfNeeded();
  const box = await target.boundingBox();
  if (!box) throw new Error(`nothing drawn to point at: ${target.toString()}`);
  return { x: box.x + box.width * sx, y: box.y + box.height * sy };
}

// ── the tracks ─────────────────────────────────────────────────────────────

/** The tracks the arrangement draws, top to bottom: `{ id, kind }`. */
export function tracks(page: Page): Promise<{ id: string; kind: string | null }[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll('[data-testid^="track-header-"]')].map((header) => ({
      id: (header.getAttribute('data-testid') ?? '').slice('track-header-'.length),
      kind: header.getAttribute('data-kind'),
    })),
  );
}

/** The `nth` track of `kind` (`midi`, `audio`), by its id. */
export async function trackOf(page: Page, kind: string, nth = 0): Promise<string> {
  const found = (await tracks(page)).filter((track) => track.kind === kind)[nth];
  if (!found) throw new Error(`no ${kind} track number ${nth + 1} in the arrangement`);
  return found.id;
}

/**
 * ⛔ **Selects a track as a producer does: its header pressed on its own
 * ground** — the probes' `headerGround`, never the name (a second press
 * renames) or the corner (the Explorer's splitter).
 */
export async function selectTrack(page: Page, hand: Hand, track: string): Promise<void> {
  const header = page.getByTestId(`track-header-${track}`);
  await header.scrollIntoViewIfNeeded();
  const boxes = await header.evaluate((element) => {
    const box = (part: Element | null) => {
      if (part === null) return null;
      const { x, y, width, height } = part.getBoundingClientRect();
      return { x, y, width, height };
    };
    return {
      header: box(element),
      line: box(element.querySelector('.wavelyne-track-line')),
      fill: box(element.querySelector('.wavelyne-region-fill')),
    };
  });
  const ground = headerGround(boxes);
  if (ground === null || boxes.header === null) {
    throw new Error(`track ${track}'s header has no ground to press`);
  }
  const point = { x: boxes.header.x + ground.x, y: boxes.header.y + ground.y };
  if (hand) await hand.click(point);
  else await page.mouse.click(point.x, point.y);
  await expect(header).toHaveAttribute('data-selected', 'true');
}

// ── the Pattern Rack ───────────────────────────────────────────────────────

/** A new pattern, opened, a row for each MIDI track (`pattern-add`). */
export async function newPattern(page: Page, hand: Hand): Promise<void> {
  const rows = page.locator('[data-testid^="pattern-row-"]');
  const before = await rows.count();
  await press(hand, page.getByTestId('pattern-add'));
  await expect.poll(() => rows.count(), { timeout: 10_000 }).toBeGreaterThan(before);
}

/**
 * ⛔ **An instrument on a track of its own, as a row of the open pattern**,
 * in one step: the rack's `+`, its search, the instrument (`typeId` where it is
 * known, else the first the search finds). Answers the new track's id.
 */
export async function instrumentRow(
  page: Page,
  hand: Hand,
  { search, typeId }: { search: string; typeId?: string },
): Promise<string> {
  const before = new Set((await tracks(page)).map((track) => track.id));
  await press(hand, page.getByTestId('pattern-plus'));
  await typeInto(page, hand, page.getByTestId('pattern-plus-search'), search);
  const choice = typeId
    ? page.getByTestId(`pattern-plus-instrument-${typeId}`)
    : page.locator('[data-testid^="pattern-plus-instrument-"]').first();
  await expect(choice, `the rack's + found no instrument for "${search}"`).toBeVisible();
  await press(hand, choice);
  let added: string | undefined;
  await expect
    .poll(
      async () => {
        added = (await tracks(page)).find((track) => !before.has(track.id))?.id;
        return added;
      },
      { timeout: 15_000, message: `no track came with "${search}"` },
    )
    .toBeTruthy();
  if (added === undefined) throw new Error(`no track came with "${search}"`);
  await expect(page.getByTestId(`pattern-row-${added}`)).toBeVisible();
  return added;
}

/** The pitches a row writes, one per line of steps (a drum row has several). */
export function voicesOf(page: Page, track: string): Promise<number[]> {
  return page.evaluate(
    (id) =>
      [...document.querySelectorAll(`[data-testid^="rack-voice-${id}-"]`)].map((voice) =>
        Number((voice.getAttribute('data-testid') ?? '').split('-').pop()),
      ),
    track,
  );
}

/** One step of a row's line (`voice`: which line, from the top). */
export async function stepOf(page: Page, track: string, at: number, voice = 0): Promise<Locator> {
  const pitches = await voicesOf(page, track);
  const pitch = pitches[voice];
  if (pitch === undefined) {
    // a melodic row has one line and no voice name: its steps carry its note
    const any = page.locator(`[data-testid^="rack-step-${track}-"][data-testid$="-${at}"]`).first();
    await expect(any, `track ${track}'s row has no step ${at}`).toBeAttached();
    return any;
  }
  return page.getByTestId(`rack-step-${track}-${pitch}-${at}`);
}

/** Steps lit on a row's line, each pressed. */
export async function lightSteps(
  page: Page,
  hand: Hand,
  track: string,
  ats: readonly number[],
  voice = 0,
): Promise<void> {
  for (const at of ats) {
    const step = await stepOf(page, track, at, voice);
    if ((await step.getAttribute('data-on')) === 'true') continue;
    await press(hand, step);
    if (hand) await hand.hold(60);
  }
}

/** A run of steps lit by one drag along a line, as a producer sweeps them on. */
export async function sweepSteps(
  page: Page,
  hand: Hand,
  track: string,
  from: number,
  to: number,
  voice = 0,
): Promise<void> {
  const start = await spot(await stepOf(page, track, from, voice));
  const end = await spot(await stepOf(page, track, to, voice));
  await along(page, hand, [start, end], 1100);
}

// ── the transport ──────────────────────────────────────────────────────────

/** Pattern (the open pattern, looped) or Song (the arrangement). */
export async function listenTo(page: Page, hand: Hand, mode: 'pattern' | 'song'): Promise<void> {
  const key = page.getByTestId(`transport-listen-${mode}`);
  if ((await key.getAttribute('aria-pressed')) !== 'true') await press(hand, key);
  await expect(key).toHaveAttribute('aria-pressed', 'true');
}

/** Play, if it is not playing. ⚠ Disabled while no audio device runs: said, not waited out. */
export async function play(page: Page, hand: Hand): Promise<void> {
  const key = page.getByTestId('transport-play');
  await expect(key, 'Play is disabled: no audio device is running').toBeEnabled();
  if ((await key.getAttribute('aria-pressed')) !== 'true') await press(hand, key);
  await expect(key).toHaveAttribute('aria-pressed', 'true');
}

export async function stop(page: Page, hand: Hand): Promise<void> {
  await press(hand, page.getByTestId('transport-stop'));
}

// ── the Explorer and the rack ──────────────────────────────────────────────

/** The device cards in the rack, by card id, in chain order. */
export function cardsOf(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll('[data-testid^="device-card-"]')].map((card) =>
      (card.getAttribute('data-testid') ?? '').slice('device-card-'.length),
    ),
  );
}

/** The Editor's rack in view (docked: its Rack tab). */
export async function showRack(page: Page, hand: Hand): Promise<void> {
  const tab = page.getByTestId('editor-tab-rack');
  if ((await tab.getAttribute('aria-selected')) !== 'true') await press(hand, tab);
  await expect(page.getByTestId('editor-rack')).toBeVisible();
}

/**
 * ⛔ **A device on the selected track, from the Explorer** — its place, its
 * search, its Add — as a producer adds one. Answers the new card's id.
 * ⚠ The track must be selected first: Add is disabled with none.
 */
export async function addDevice(
  page: Page,
  hand: Hand,
  { place, search, typeId }: { place: string; search: string; typeId: string },
): Promise<string> {
  await showRack(page, null);
  const before = new Set(await cardsOf(page));
  await press(hand, page.getByTestId(`browser-place-${place}`));
  await typeInto(page, hand, page.getByTestId('plugins-filter'), search);
  const add = page.getByTestId(`plugin-add-${typeId}`);
  await expect(add, `${typeId} cannot be added: is a track selected?`).toBeEnabled();
  await press(hand, add);
  let card: string | undefined;
  await expect
    .poll(
      async () => {
        card = (await cardsOf(page)).find((id) => !before.has(id));
        return card;
      },
      { timeout: 15_000, message: `${typeId} reached no card in the rack` },
    )
    .toBeTruthy();
  if (card === undefined) throw new Error(`${typeId} reached no card in the rack`);
  return card;
}

/** A card's panel opened (its Open toggles, so it is pressed only while closed). */
export async function openCard(
  page: Page,
  hand: Hand,
  card: string,
  shows: string,
): Promise<Locator> {
  await showRack(page, null);
  const face = page.getByTestId(shows);
  if (!(await face.isVisible().catch(() => false))) {
    await press(hand, page.getByTestId(`device-open-${card}`));
  }
  await expect(face, `the card's panel showed no ${shows}`).toBeVisible({ timeout: 15_000 });
  await face.scrollIntoViewIfNeeded();
  return face;
}

/**
 * A knob or fader turned by a drag: up is more. ⚠ Pressed near its top, not
 * its middle: a press near a knob's centre turns it fine, at a quarter of the
 * pace (Wavelyne Wavetable's knobs, `controls/gesture.tsx`).
 */
export async function turn(hand: Director, knob: Locator, up: number, ms = 900): Promise<void> {
  await hand.drag(await spot(knob, 0.5, 0.2), 0, -up, ms);
}

/** Presses a control on camera. */
export async function tap(hand: Director, target: Locator): Promise<void> {
  await hand.click(target);
}

/**
 * The line of a row whose name matches (`Kick`, `Snare`, `Hat`), by its place
 * from the top, or `fallback` where no line is named so.
 */
export async function lineOf(
  page: Page,
  track: string,
  name: RegExp,
  fallback: number,
): Promise<number> {
  const pitches = await voicesOf(page, track);
  for (const [at, pitch] of pitches.entries()) {
    const said = await page
      .getByTestId(`rack-name-${track}-${pitch}`)
      .textContent()
      .catch(() => null);
    if (said !== null && name.test(said)) return at;
  }
  return Math.min(fallback, Math.max(0, pitches.length - 1));
}

// ── the arrangement ────────────────────────────────────────────────────────

/** The arrangement canvas's box. */
export async function canvasBox(page: Page) {
  const box = await page.getByTestId('arrangement-canvas').boundingBox();
  if (!box) throw new Error('the arrangement is not on screen');
  return box;
}

/** The middle of a track's lane, across the canvas, `share` of the way along. */
export async function laneAt(page: Page, track: string, share: number): Promise<Point> {
  const header = page.getByTestId(`track-header-${track}`);
  await header.scrollIntoViewIfNeeded();
  const row = await header.boundingBox();
  if (!row) throw new Error(`track ${track}'s lane is not on screen`);
  const canvas = await canvasBox(page);
  return { x: canvas.x + canvas.width * share, y: row.y + row.height / 2 };
}

// ── Settings ───────────────────────────────────────────────────────────────

/** Settings opened on one of its tabs. */
async function settingsAt(page: Page, hand: Hand, tab: string): Promise<void> {
  await press(hand, page.getByTestId('panel-button-settings'));
  await expect(page.getByTestId('settings')).toBeVisible();
  await press(hand, page.getByTestId(`settings-tab-${tab}`));
}

async function closeSettings(page: Page): Promise<void> {
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('settings')).toBeHidden();
}

/**
 * ⛔ **The theme, changed on camera, as a producer changes it**: Settings ▸
 * Appearance. ⚠ Its control is a native select, whose list WebView2 draws in a
 * window of its own: the hand points and the value is set as the keyboard would.
 */
export async function themeTo(page: Page, hand: Director, theme: 'light' | 'dark'): Promise<void> {
  await settingsAt(page, hand, 'appearance');
  await hand.choose(
    page.getByTestId('settings-theme'),
    theme,
    theme === 'light' ? 'Light' : 'Dark',
  );
  await closeSettings(page);
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
}

/**
 * The export folder, off camera, in the scratch profile (`SHOWCASE_SCRATCH`):
 * with one set, File ▸ Export writes there with no system dialog.
 */
export async function exportFolder(page: Page): Promise<string> {
  const scratch = process.env.SHOWCASE_SCRATCH;
  if (!scratch) throw new Error('SHOWCASE_SCRATCH is not set: run `npm run showcase`');
  const folder = join(scratch, 'Exports');
  mkdirSync(folder, { recursive: true });
  await settingsAt(page, null, 'export');
  await page.getByTestId('export-folder').fill(folder);
  await page.getByTestId('export-folder').press('Tab');
  await closeSettings(page);
  return folder;
}

// ── a sounding track ───────────────────────────────────────────────────────

/** A short figure for a melodic row: off-beat stabs with gaps between. */
export const FIGURE = [0, 3, 6, 8, 11, 14] as const;

/**
 * ⛔ **Sound going through the rack, off camera**: a new pattern, an instrument
 * on a row of its own with a figure lit, the pattern looping. Every face's
 * live picture needs sound through it (its readings are taken only while it is
 * on screen and something plays). Answers the sounding track, selected, so a
 * device added next lands on it.
 */
export async function soundingTrack(
  page: Page,
  instrument: { search: string; typeId?: string },
): Promise<string> {
  await newPattern(page, null);
  const track = await instrumentRow(page, null, instrument);
  await lightSteps(page, null, track, FIGURE);
  await listenTo(page, null, 'pattern');
  await play(page, null);
  await selectTrack(page, null, track);
  return track;
}

// ── the feature videos ─────────────────────────────────────────────────────

/** One face's short silent video (`npm run showcase`). */
export type FaceTour = {
  /** The video's name: `face-eq`. */
  name: string;
  /** What the test says it films. */
  title: string;
  /** The device: its registry id, its Explorer place and the word that finds it. */
  device: { typeId: string; place: 'audioEffects' | 'instruments'; search: string };
  /** The face's root test id: `face-eq`. */
  root: string;
  /**
   * What sounds through it: an instrument found by the Pattern Rack's `+`. ⚠ An
   * instrument face is its own sound: `null`, and the device goes on the row.
   */
  voice: { search: string; typeId?: string } | null;
  /** The hand's part: what the face does on camera, 8–15 s. */
  moves: (page: Page, hand: Director, face: Locator) => Promise<void>;
};

/**
 * ⛔ **A face filmed**: off camera, sound through a fresh track and the device
 * added and opened; on camera, the hand over the face doing what it does.
 */
export function filmFace(tour: FaceTour): void {
  test(tour.title, async () => {
    const { browser, page, director } = await openApp();
    const camera = new Camera(page);
    director.films(camera);
    try {
      let card: string;
      if (tour.voice === null) {
        await newPattern(page, null);
        const track = await instrumentRow(page, null, {
          search: tour.device.search,
          typeId: tour.device.typeId,
        });
        await lightSteps(page, null, track, FIGURE);
        await listenTo(page, null, 'pattern');
        await play(page, null);
        await selectTrack(page, null, track);
        const cards = await cardsOf(page);
        const last = cards[cards.length - 1];
        if (last === undefined) throw new Error(`${tour.device.typeId} put no card in the rack`);
        card = last;
      } else {
        await soundingTrack(page, tour.voice);
        card = await addDevice(page, null, tour.device);
      }
      const face = await openCard(page, null, card, tour.root);

      await camera.roll();
      await director.hold(700);
      await director.point(face, 600);
      await tour.moves(page, director, face);
      camera.poster();
      await director.hold(900);
      await camera.cut(tour.name);
    } finally {
      await browser.close();
    }
  });
}
