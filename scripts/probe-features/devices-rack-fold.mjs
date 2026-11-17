// A feature probe (TASK-102's collapse; the owner, 2026-11-17: *"it should be like ableton's
// collapsed rack where it shows the main knobs"*, with Ableton's EQ Eight small and expanded, and
// *"ensure that you do the ui cards the right way for all the plugins, not just some of them"*):
// on the release app, a rack of more than four devices draws collapsed, and EVERY stock device's
// folded card is Ableton's small card: its head, its picture, its main knobs and its acts.
//
// - every stock device of the roster (`look/roster.json`: instruments, note devices, effects) on
//   a MIDI track of its own instrument's, each track five devices or more: every rack collapsed;
// - each folded card shows what the same card shows expanded (its picture, its main knobs, its
//   Open where it has one), its Reload and its Remove; only its *Sidechain from* and its latency
//   wait for the rack to be expanded; the folded cards stand one height;
// - a main knob turned on a folded card reaches the engine; Open on a folded card opens its face,
//   the rack still folded; Remove takes its device off;
// - every card's head is Ableton's (the owner, 2026-11-17: *"you should just have to click the
//   light to turn on and off the plugin"*; the up arrow on the small card, down on the expanded):
//   the set's lamp first, and beside it, where the card opens to more, the arrow; the lamp
//   switches the device in the engine, the arrow expands the card to its face and retracts it;
// - a picture of a folded rack in both themes.
//
// ⚠ Written 2026-11-17 and run on the release build of the same night.
import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  addDevice,
  addTrack,
  cardShown,
  missingControls,
  rackExpanded,
} from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, setTheme, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'rack-fold');
const PROFILE = join(OUT, 'profile');
const PORT = 9397;
const TAG = process.argv[2] ?? 'run';

/** Every stock device the look knows, by domain. */
const ROSTER = JSON.parse(
  readFileSync(resolve('src/components/devices/look/roster.json'), 'utf8'),
).devices;
const ofDomain = (domain) =>
  Object.entries(ROSTER)
    .filter(([, device]) => device.domain === domain)
    .map(([type]) => type)
    .sort();
const INSTRUMENTS = ofDomain('instrument');
const NOTES = ofDomain('note');
const EFFECTS = ofDomain('audio');
/** ⚠ One MIDI track an instrument, the note devices and the effects dealt round them. */
const dealt = (list, at) => list.filter((_, n) => n % INSTRUMENTS.length === at);

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-rack-fold.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** What each card on `page`'s rack shows: its id, its name, its height and which parts have a box. */
const partsShown = (page) =>
  page.getByTestId('device-rack').evaluate((rack) => {
    const seen = (node) => node !== null && node.getBoundingClientRect().width > 0;
    return [...rack.querySelectorAll('.wavelyne-device-card')].map((card) => ({
      id: (card.getAttribute('data-testid') ?? '').replace(/^device-card-/, ''),
      name: card.querySelector('.wavelyne-device-name')?.textContent ?? '',
      height: Math.round(card.getBoundingClientRect().height),
      knobs: seen(card.querySelector('.wavelyne-device-card-knobs')),
      open: seen(card.querySelector('[data-testid^="device-open-"]')),
      reload: seen(card.querySelector('[data-testid^="device-reload-"]')),
      remove: seen(card.querySelector('[data-testid^="device-remove-"]')),
      picture: seen(card.querySelector('.wavelyne-device-card-picture')),
      sidechain: seen(card.querySelector('.wavelyne-device-sidechain')),
      latency: seen(card.querySelector('.wavelyne-device-latency')),
      head: [...card.querySelectorAll('.wavelyne-device-card-head button')].map(
        (button) => button.getAttribute('data-testid') ?? '',
      ),
      lamp: card.querySelector('.wavelyne-device-card-head button')?.className ?? '',
      glyph:
        card.querySelector('[data-testid^="device-open-"] svg')?.getAttribute('data-glyph') ?? '',
    }));
  });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);

  // ── Every stock device on a rack of five or more ────────────────────────────────────────────
  const tracks = [];
  const refused = [];
  for (const [at, instrument] of INSTRUMENTS.entries()) {
    const track = await addTrack(win, 'midi', `Fold ${String(at + 1)}`);
    const cards = {};
    const put = async (type, where) => {
      try {
        cards[type] = await addDevice(win, track, type, where);
      } catch (error) {
        refused.push(`${type}: ${String(error)}`);
      }
    };
    await put(instrument);
    for (const type of dealt(NOTES, at)) await put(type, 0);
    for (const type of dealt(EFFECTS, at)) await put(type);
    tracks.push({ track, cards });
  }
  const placed = tracks.reduce((sum, each) => sum + Object.keys(each.cards).length, 0);
  check(
    `every stock device lands on a rack (${String(Object.keys(ROSTER).length)})`,
    refused.length === 0 && placed === Object.keys(ROSTER).length,
    refused.join('; '),
  );

  // ── Each rack folded: each card what it is expanded, less its picker and its latency ────────
  const heights = [];
  let first = null;
  for (const [at, { track, cards }] of tracks.entries()) {
    const ids = Object.values(cards).map((card) => card.id);
    if (ids.length === 0) continue;
    const page = await cardShown(win, track, ids[0]);
    if (page === null) {
      check(`rack ${String(at + 1)} is shown`, false);
      continue;
    }
    if (first === null) first = { page, track, cards };
    const rack = page.getByTestId('device-rack');
    const state = await poll(
      () => rack.getAttribute('data-collapsed').catch(() => null),
      (each) => each !== null,
      10_000,
    );
    check(
      `rack ${String(at + 1)} (${String(ids.length)} devices) draws collapsed`,
      state === 'true',
      String(state),
    );
    const folded = await partsShown(page);
    await rackExpanded(page);
    const whole = await poll(
      () => partsShown(page),
      (each) => each.every((card) => card.latency),
      10_000,
    );
    for (const card of folded) {
      const open = whole?.find((each) => each.id === card.id);
      const why = JSON.stringify({ folded: card, expanded: open });
      check(
        `${card.name}: folded, its picture, main knobs and Open as expanded; Reload and Remove`,
        open !== undefined &&
          card.picture === open.picture &&
          card.knobs === open.knobs &&
          card.open === open.open &&
          card.reload &&
          card.remove,
        why,
      );
      check(
        `${card.name}: …its Sidechain from and its latency wait for the rack to expand`,
        !card.sidechain && !card.latency && open?.latency === true,
        why,
      );
      check(
        `${card.name}: its head starts with the lamp, the arrow beside it where it opens`,
        card.lamp.includes('wavelyne-lamp-toggle') &&
          card.head[0] === `device-power-${card.id}` &&
          (!card.open ||
            (card.head[1] === `device-open-${card.id}` && card.glyph === 'expandCard')),
        JSON.stringify({ head: card.head, glyph: card.glyph }),
      );
      heights.push([card.name, card.height]);
    }
    // ── Each card expanded by its arrow: its face, with every control it has ─────────────────
    // ⛔ The owner, 2026-11-17: *"the ui cards for the main knobs and then the expanded one's with
    // all the knobs for all plugins"*. Each arrow pressed, the face walked (its tabs, kinds and
    // units) for every control the engine lists, then the arrow pressed again to retract it.
    for (const [type, made] of Object.entries(cards)) {
      const arrow = page.getByTestId(`device-open-${made.id}`);
      if ((await arrow.count()) === 0) {
        check(`${type}: its card has an arrow to expand it`, false);
        continue;
      }
      await arrow.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
      await arrow.click({ timeout: 10_000 }).catch(() => {});
      const panel = page.getByTestId(`device-panel-${type}`);
      const expanded = await shows(panel, 'visible', 15_000);
      const view = await invoke(win, 'device_panel', { track, device: made.id }).catch(() => null);
      const ids = (view?.params ?? []).map((param) => param.id);
      // ⚠ Its main controls, found on the face as it opens: every control of every face is walked
      // by `src/components/devices/everycard.test.tsx`, all ninety, before any build. Walking each
      // face's every tab and unit here took twenty minutes of the shared screen (2026-11-17).
      const main = ROSTER[type]?.card ?? [];
      const owed = expanded ? await missingControls(page, type, [...main], { walk: false }) : main;
      check(
        `${type}: ⛔ its arrow expands it to its face (its ${String(ids.length)} controls), its main ones on it`,
        expanded && ids.length > 0 && owed.length === 0,
        expanded ? `missing ${owed.slice(0, 12).join(', ')}` : 'no face',
      );
      await arrow.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
      await arrow.click({ timeout: 10_000 }).catch(() => {});
      check(`${type}: …and its arrow retracts it`, await shows(panel, 'hidden', 10_000));
    }
    // ⚠ Folded again for the next track is the rack's own: a track's rack is seeded afresh.
  }
  const tallest = Math.max(...heights.map(([, height]) => height));
  const shortest = Math.min(...heights.map(([, height]) => height));
  check(
    `⛔ every folded card stands one height (${String(heights.length)} cards)`,
    tallest - shortest <= 2,
    `${String(shortest)} to ${String(tallest)} px: ` +
      heights
        .filter(([, height]) => height !== shortest)
        .map(([name, height]) => `${name} ${String(height)}`)
        .join(', '),
  );

  // ── On the first rack, folded: a knob, Open, Remove ─────────────────────────────────────────
  if (first !== null) {
    const { track, cards } = first;
    const page = await cardShown(win, tracks[1].track, Object.values(tracks[1].cards)[0].id);
    const back = await cardShown(win, track, Object.values(cards)[0].id);
    const shown = back ?? page;
    const rack = shown.getByTestId('device-rack');
    check(
      'the first rack is folded again, seeded afresh',
      (await rack.getAttribute('data-collapsed').catch(() => null)) === 'true',
    );
    const view = await invoke(win, 'device_rack', { track });
    const knobbed = view.cards.find((card) => card.domain === 'audio' && card.knobs.length > 0);
    const knobOf = async () =>
      (await invoke(win, 'device_rack', { track })).cards.find((card) => card.id === knobbed?.id)
        ?.knobs[0]?.param ?? null;
    const before = await knobOf();
    const control = shown.getByTestId(`device-knob-${knobbed?.id ?? ''}-${before?.id ?? ''}`);
    await control.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await control.focus().catch(() => {});
    await shown.keyboard.press('ArrowUp');
    const after = await poll(
      knobOf,
      (param) => param !== null && param.value !== before?.value,
      10_000,
    );
    check(
      '⛔ a main knob turned on a folded card reaches the engine',
      before !== null && after !== null && after.value !== before.value,
      `${knobbed?.name}: ${before?.id}: ${String(before?.value)} → ${String(after?.value)}`,
    );

    // ⛔ The light switches the device, in the engine, both ways.
    const enabledOf = async () =>
      (await invoke(win, 'device_rack', { track })).cards.find((card) => card.id === knobbed?.id)
        ?.enabled;
    const lamp = shown.getByTestId(`device-power-${knobbed?.id ?? ''}`);
    await lamp.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await lamp.click({ timeout: 10_000 }).catch(() => {});
    const off = await poll(enabledOf, (each) => each === false, 10_000);
    check(
      '⛔ a click on the light switches the device off',
      off === false && (await lamp.getAttribute('aria-pressed')) === 'false',
    );
    await lamp.click({ timeout: 10_000 }).catch(() => {});
    const on = await poll(enabledOf, (each) => each === true, 10_000);
    check(
      '…and again switches it on',
      on === true && (await lamp.getAttribute('aria-pressed')) === 'true',
    );

    // ⛔ The arrow expands the card to its face (up), and retracts it (down, lit).
    const open = shown.getByTestId(`device-open-${knobbed?.id ?? ''}`);
    await open.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await open.click({ timeout: 10_000 }).catch(() => {});
    const panel = shown.locator('[data-testid^="device-panel-"]').first();
    check(
      '⛔ the arrow on a folded card expands it to its face',
      await shows(panel, 'visible', 15_000),
    );
    check(
      '…the arrow pointing down now, lit',
      (await open
        .locator('svg')
        .getAttribute('data-glyph')
        .catch(() => null)) === 'retractCard' &&
        (await open.getAttribute('aria-pressed')) === 'true',
    );
    check(
      '…and the rack stays folded',
      (await rack.getAttribute('data-collapsed').catch(() => null)) === 'true',
    );
    await shown.mouse.move(3, 3).catch(() => {});
    await shown.waitForTimeout(500);
    await rack.screenshot({ path: join(OUT, 'card-expanded-dark.png') }).catch(() => {});
    await open.click({ timeout: 10_000 }).catch(() => {});
    check('…and the arrow again retracts it', await shows(panel, 'hidden', 10_000));
    check(
      '…pointing up again',
      (await open
        .locator('svg')
        .getAttribute('data-glyph')
        .catch(() => null)) === 'expandCard',
    );

    // ⛔⛔ Grouping, Ableton's way (the owner, 2026-11-17): a head pressed, a second Ctrl-pressed,
    // Ctrl+G; no checkbox anywhere between the cards.
    {
      const [first, second] = view.cards;
      check(
        '⛔ no checkbox between the cards',
        (await rack.locator('input[type="checkbox"]').count()) === 0,
      );
      const one = shown.getByTestId(`device-select-${first?.id ?? ''}`);
      const two = shown.getByTestId(`device-select-${second?.id ?? ''}`);
      await one.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
      await one.click({ timeout: 10_000 }).catch(() => {});
      await two.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
      await two.click({ modifiers: ['Control'], timeout: 10_000 }).catch(() => {});
      check(
        'a head pressed and a second Ctrl-pressed are both selected, their heads lit',
        (await one.getAttribute('aria-pressed')) === 'true' &&
          (await two.getAttribute('aria-pressed')) === 'true',
      );
      await shown.keyboard.press('Control+g');
      const grouped = await poll(
        () => invoke(win, 'device_rack', { track }),
        (each) => each.groups.length > 0,
        10_000,
      );
      const members = (grouped?.cards ?? []).filter((each) => each.group !== null).map((c) => c.id);
      check(
        '⛔ Ctrl+G groups them, Ableton’s way',
        members.length === 2 && members.includes(first?.id) && members.includes(second?.id),
        JSON.stringify(members),
      );
      // ⛔ Drawn Ableton's way: one frame round its cards, its header across the top.
      const id = grouped?.groups[0]?.id;
      const frame = shown.getByTestId(`device-group-frame-${String(id)}`);
      await shown
        .waitForSelector(`[data-testid="device-group-frame-${String(id)}"]`, { timeout: 10_000 })
        .catch(() => null);
      const framed = await frame
        .evaluate(
          (box, ids) => {
            const bar = box.querySelector('.wavelyne-device-groupbar');
            const row = box.querySelector('.wavelyne-device-grouprow');
            const inside = ids.every((each) =>
              row?.contains(box.ownerDocument.querySelector(`[data-testid="device-card-${each}"]`)),
            );
            const barBox = bar?.getBoundingClientRect();
            const rowBox = row?.getBoundingClientRect();
            return {
              inside,
              barOnTop:
                barBox !== undefined && rowBox !== undefined && barBox.bottom <= rowBox.top + 1,
              barAcross:
                barBox !== undefined && rowBox !== undefined && barBox.width >= rowBox.width - 2,
            };
          },
          [first?.id, second?.id],
        )
        .catch(() => null);
      check(
        '⛔ the group is one frame round its cards, its header across the top',
        framed?.inside === true && framed.barOnTop && framed.barAcross,
        JSON.stringify(framed),
      );
      await invoke(win, 'project_undo').catch(() => {});
    }

    const gone = view.cards.at(-1);
    const remove = shown.getByTestId(`device-remove-${gone?.id ?? ''}`);
    await remove.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await remove.click({ timeout: 10_000 }).catch(() => {});
    const left = await poll(
      () => invoke(win, 'device_rack', { track }),
      (each) => !each.cards.some((card) => card.id === gone?.id),
      10_000,
    );
    check(
      'Remove on a folded card takes its device off',
      left !== null && !left.cards.some((card) => card.id === gone?.id),
      `${gone?.name}: ${String(left?.cards.length)} left`,
    );
    await invoke(win, 'project_undo').catch(() => {});

    for (const theme of ['dark', 'light']) {
      await setTheme(win, theme).catch(() => {});
      await shown
        .waitForFunction(
          (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
          theme,
          { timeout: 10_000 },
        )
        .catch(() => {});
      await shown.mouse.move(3, 3).catch(() => {});
      await shown.waitForTimeout(800);
      await rack.screenshot({ path: join(OUT, `rack-folded-${theme}.png`) }).catch(() => {});
    }
    await setTheme(win, 'dark').catch(() => {});
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
