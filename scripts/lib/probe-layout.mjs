/**
 * ⛔ **THE PURE VERDICTS OF PHASES M7 TO M10'S RELEASE-WINDOW PROBE** (`probe-m7.mjs`,
 * TASK-488): what the layout pass, the windows that reopen, disabled meaning disabled and the
 * four phases' flows are judged by, written apart from the probe so each is pinned in
 * `scripts/probe-m7.test.mjs` on numbers worked out by hand. ⛔ Each is held there against the
 * vacuous pass: nothing read, nothing pressed, nothing to compare.
 *
 * ▶ Nothing here opens a window or touches a page. The probe reads the window (over CDP) and
 * hands the readings in; these say PASS or FAIL and why, in a sentence.
 */

import { samePlace } from './probe-window.mjs';

// ── The tally ─────────────────────────────────────────────────────────────

/** Every `@<area>.<feature>` id a check's name carries, in its order. */
export function idsIn(name) {
  return [...String(name ?? '').matchAll(/@([a-z][\w-]*(?:\.[\w-]+)+)/g)].map((found) => found[1]);
}

/**
 * ⛔ **The run's tally**: `results` are the checker's `{ name, ok }`. Answers the passed and
 * failed counts, the failed names, and each coverage id with whether every check that named it
 * passed (`byId`: id → `{ passed, failed }`). ⚠ No check at all is never a green run.
 */
export function tally(results) {
  const failed = results.filter((result) => !result.ok);
  const byId = new Map();
  for (const result of results) {
    for (const id of idsIn(result.name)) {
      const seen = byId.get(id) ?? { passed: 0, failed: 0 };
      if (result.ok) seen.passed += 1;
      else seen.failed += 1;
      byId.set(id, seen);
    }
  }
  return {
    total: results.length,
    passed: results.length - failed.length,
    failed: failed.length,
    failedNames: failed.map((result) => result.name),
    byId,
    green: results.length > 0 && failed.length === 0,
  };
}

/**
 * ⛔ **The ids the run named that `coverage.json` does not list yet**, and the listed ids of the
 * four phases' that the run never named. `named` the ids the run's checks carried, `listed`
 * every id in `coverage.json`, `wanted` the ids this probe exists to drive. ⚠ An id named and
 * not listed is 488.5a's to add — said, never a failure; an id wanted and never named is a hole.
 */
export function coverageGaps({ named, listed, wanted }) {
  const have = new Set(listed);
  const said = new Set(named);
  return {
    unlisted: [...said].filter((id) => !have.has(id)).sort(),
    undriven: wanted.filter((id) => !said.has(id)),
  };
}

// ── (3) Every panel laid out: the keys, the names, the tooltips ──────────

/**
 * ⛔⛔ **WHETHER A PANEL SHOWS AT MOST ITS ONE MAIN KEY** — TASK-437I: `keys` are the rendered
 * `HardButton`s (`.wavelyne-hard-button`) drawn in the panel, each `{ testId, primary, label }`,
 * and `allowed` how many the panel may show (1: its one main key; 0 for a panel with none). ⛔
 * Every one drawn must be a main key (`data-primary`). ⚠ `keys` not read (`null`) is never a
 * pass; none drawn is (a panel whose state has no main action, as TASK-437I allows).
 */
export function keysVerdict(keys, allowed = 1) {
  if (!Array.isArray(keys)) return { ok: false, why: 'the keys were not read' };
  const said = (key) => `${key.testId ?? key.label ?? '?'}${key.primary ? ' (main)' : ''}`;
  if (keys.length > allowed) {
    return {
      ok: false,
      why: `${keys.length} rendered keys, where the panel keeps ${allowed}: ${keys.map(said).join(', ')}`,
    };
  }
  const plain = keys.filter((key) => !key.primary);
  if (plain.length > 0) {
    return {
      ok: false,
      why: `a rendered key that is not the panel's main key: ${plain.map(said).join(', ')}`,
    };
  }
  return {
    ok: true,
    why: keys.length === 0 ? 'no rendered key' : `its one main key: ${keys.map(said).join(', ')}`,
  };
}

/** The accessibility roles a producer can press, pick, type in or turn. */
export const INTERACTIVE_ROLES = new Set([
  'button',
  'checkbox',
  'combobox',
  'link',
  'listbox',
  'menuitem',
  'menuitemcheckbox',
  'menuitemradio',
  'option',
  'radio',
  'scrollbar',
  'searchbox',
  'slider',
  'spinbutton',
  'switch',
  'tab',
  'textbox',
  'treeitem',
  'gridcell',
]);

/**
 * ⛔ **Whether an accessible name is a key's raw id rather than words** — a translation key
 * (`panels.mixer`, `arrange.tools.paint`), an interpolation left unfilled (`{{count}}`), a test
 * id or a parameter's id (`device-open-12`, `cutoff_hz`, `gainDb`). ⚠ Words with a space, a
 * single word, a number, a note name (`C#4`) or an abbreviation (`BPM`, `dB`) are words.
 */
export function rawIdName(name) {
  const text = String(name ?? '').trim();
  if (text === '') return false;
  if (/\{\{\s*\w+\s*\}\}/.test(text)) return true;
  if (/\s/.test(text)) return false;
  if (/^[a-z][\w-]*(\.[a-z0-9][\w-]*)+$/i.test(text) && !/^\d/.test(text)) {
    // ⚠ A number with a decimal point, a version and a file name are words.
    return !/^\d+([.,]\d+)*$/.test(text) && !/\.(wav|mid|midi|flac|mp3|ogg|aif|aiff)$/i.test(text);
  }
  if (/^[a-z0-9]+(_[a-z0-9]+)+$/i.test(text)) return true;
  if (/^[a-z]+(-[a-z0-9]+){1,}$/.test(text)) return true;
  if (/^[a-z]+[A-Z][A-Za-z0-9]*$/.test(text) && !/^(dB|kHz|mL|iOS)$/.test(text)) return true;
  return false;
}

/**
 * ⛔⛔ **WHETHER EVERY CONTROL OF A PANEL IS FOUND BY ITS NAME** — TASK-437I: `controls` are
 * the panel's interactive accessibility nodes, each `{ role, name, testId }` (the engine's own
 * computed name, read over CDP). ⛔ None unnamed, none named by a raw id ([`rawIdName`]). ⚠
 * None read is never a pass.
 */
export function namesVerdict(controls) {
  if (!Array.isArray(controls) || controls.length === 0) {
    return { ok: false, unnamed: [], raw: [], why: 'no control read' };
  }
  const where = (control) => `${control.role} ${control.testId ?? '(no test id)'}`;
  const unnamed = controls.filter((control) => String(control.name ?? '').trim() === '');
  const raw = controls.filter((control) => rawIdName(control.name));
  const problems = [];
  if (unnamed.length > 0) {
    problems.push(`${unnamed.length} unnamed: ${unnamed.slice(0, 6).map(where).join(', ')}`);
  }
  if (raw.length > 0) {
    problems.push(
      `${raw.length} named by a raw id: ${raw
        .slice(0, 6)
        .map((control) => `${where(control)} "${control.name}"`)
        .join(', ')}`,
    );
  }
  return problems.length === 0
    ? { ok: true, unnamed, raw, why: `${controls.length} controls, each named in words` }
    : { ok: false, unnamed, raw, why: problems.join('; ') };
}

/**
 * ⛔ **THE DOM UNDER A PANEL'S ROOT**, from CDP's `DOM.getDocument({ depth: -1 })` (`{
 * backendNodeId, attributes: [name, value, …], children }`): every node under the element whose
 * `data-testid` is `testId`, the root included, as a map of `backendNodeId` → its own
 * `data-testid` (`null` for none). ⚠ No such element answers `null`.
 */
export function domSubtree(document, testId) {
  const testIdOf = (node) => {
    const attributes = node?.attributes ?? [];
    for (let at = 0; at + 1 < attributes.length; at += 2) {
      if (attributes[at] === 'data-testid') return attributes[at + 1];
    }
    return null;
  };
  const find = (node) => {
    if (node === undefined || node === null) return null;
    if (testIdOf(node) === testId) return node;
    for (const child of node.children ?? []) {
      const found = find(child);
      if (found !== null) return found;
    }
    return null;
  };
  const root = find(document);
  if (root === null) return null;
  const out = new Map();
  const collect = (node) => {
    out.set(node.backendNodeId, testIdOf(node));
    for (const child of node.children ?? []) collect(child);
  };
  collect(root);
  return out;
}

/**
 * ⛔ **A PANEL'S CONTROLS, AS THE ENGINE NAMES THEM** — `nodes` are CDP's
 * `Accessibility.getFullAXTree` (`{ role: { value }, name: { value }, ignored,
 * backendDOMNodeId, properties }`) and `subtree` [`domSubtree`]'s map. Answers every
 * interactive, unignored node whose DOM node is in the panel, as `{ role, name, testId,
 * disabled }`, in the tree's order. ⚠ No subtree answers `null`.
 */
export function axWithin(nodes, subtree) {
  if (subtree === null || subtree === undefined) return null;
  const out = [];
  for (const node of nodes ?? []) {
    const role = node.role?.value;
    if (node.ignored || !INTERACTIVE_ROLES.has(role) || !subtree.has(node.backendDOMNodeId)) {
      continue;
    }
    out.push({
      role,
      name: String(node.name?.value ?? ''),
      testId: subtree.get(node.backendDOMNodeId) ?? null,
      disabled: (node.properties ?? []).some(
        (property) => property.name === 'disabled' && property.value?.value === true,
      ),
    });
  }
  return out;
}

/** A tip's words with its spaces folded: the layer may wrap a long tip. */
const fold = (text) =>
  String(text ?? '')
    .replace(/\s+/g, ' ')
    .trim();

/**
 * ⛔ **WHETHER A TOOLTIP SHOWED WHAT ITS CONTROL SAYS** — `expected` the control's `data-tip`,
 * `shown` what the kit's tooltip layer drew while the pointer was over it (`null` for nothing
 * drawn). ⚠ Matched on words, the spaces folded ([`fold`]).
 */
export function tipVerdict(expected, shown) {
  if (fold(expected) === '') return { ok: false, why: 'no tip to look for' };
  if (shown === null || shown === undefined || fold(shown) === '') {
    return { ok: false, why: `"${fold(expected).slice(0, 60)}" never showed` };
  }
  return fold(shown).includes(fold(expected))
    ? { ok: true, why: `"${fold(shown).slice(0, 60)}"` }
    : {
        ok: false,
        why: `showed "${fold(shown).slice(0, 60)}", not "${fold(expected).slice(0, 60)}"`,
      };
}

/**
 * Which of `total` items a capped walk visits: every one up to `cap`, else `cap` spread evenly
 * from the first to the last. Answers indexes.
 */
export function spread(total, cap) {
  if (!(total > 0) || !(cap > 0)) return [];
  if (total <= cap) return Array.from({ length: total }, (_, at) => at);
  if (cap === 1) return [0];
  const out = new Set();
  for (let at = 0; at < cap; at += 1) out.add(Math.round((at * (total - 1)) / (cap - 1)));
  return [...out];
}

// ── (2) Disabled means disabled (TASK-430A) ───────────────────────────────

/** The look a hover could change on a control, as `getComputedStyle` reads it. */
export const HOVER_LOOK = [
  'background-color',
  'background-image',
  'color',
  'border-color',
  'box-shadow',
  'filter',
  'opacity',
  'outline-color',
  'transform',
  'translate',
  'scale',
];

/** The properties of `look` that differ between two readings of it, as `name: a → b`. */
export function lookChanged(rest, hover, look = HOVER_LOOK) {
  if (rest === null || rest === undefined || hover === null || hover === undefined) return null;
  return look
    .filter((name) => (rest[name] ?? '') !== (hover[name] ?? ''))
    .map((name) => `${name}: ${rest[name]} → ${hover[name]}`);
}

/**
 * The commands asked during a press that the window was not already asking on its own: `asked`
 * the commands asked in the press's window, `background` those asked while nothing was pressed
 * (the meters, the transport's clock).
 */
export function newCalls(asked, background) {
  const quiet = new Set(background);
  return asked.filter((command) => !quiet.has(command));
}

/**
 * ⛔⛔ **WHETHER A DISABLED CONTROL ANSWERED NOTHING** — TASK-430A (owner, 2026-11-04: *"when a
 * button is disabled, you should not be able to click it whatsoever"*). One reading of one
 * control: `pressed` whether the probe's press reached it (the pointer's own point lands on it),
 * `calls` the commands asked during the press, hover and keys not already in the background
 * ([`newCalls`]), `before` and `after` what the window holds either side (the project's summary,
 * every control's state, any menu or dialog open), and `look` the hover's changes
 * ([`lookChanged`]). ⛔ A press that never reached it proves nothing: not a pass. Its tooltip is
 * [`whyVerdict`]'s.
 */
export function disabledVerdict({ pressed, calls, before, after, look }) {
  if (pressed !== true) {
    return { ok: false, why: `the press never reached it${pressed ? `: ${pressed}` : ''}` };
  }
  const problems = [];
  if (Array.isArray(calls) && calls.length > 0) {
    problems.push(`it asked ${[...new Set(calls)].join(', ')}`);
  }
  if (before === undefined || after === undefined) problems.push('the window was not read');
  else if (JSON.stringify(before) !== JSON.stringify(after)) {
    const changed = Object.keys({ ...before, ...after }).filter(
      (key) => JSON.stringify(before?.[key]) !== JSON.stringify(after?.[key]),
    );
    problems.push(`the window changed: ${changed.join(', ')}`);
  }
  if (look === null || look === undefined) problems.push('its look was not read');
  else if (look.length > 0) problems.push(`a hover look: ${look.slice(0, 3).join('; ')}`);
  return problems.length === 0
    ? { ok: true, why: 'nothing answered' }
    : { ok: false, why: problems.join('; ') };
}

/**
 * ⛔ **WHETHER A DISABLED CONTROL'S TOOLTIP SAYS WHY** — TASK-430A, the kit's `disabledReason`:
 * a disabled kit control's `data-tip` becomes *"<label> — <reason>"*. `tips` are the disabled
 * controls that carry a `data-tip`, each `{ testId, name, shown }` (`shown` what the tooltip
 * layer drew, its key taken off). ⛔ A tip that never showed, or that says only the control's
 * own name, says nothing of why. ⚠ No disabled control with a tip is nothing to judge (`null`).
 */
export function whyVerdict(tips) {
  if (!Array.isArray(tips) || tips.length === 0) return null;
  const words = (text) => fold(text).toLowerCase();
  const silent = tips.filter((tip) => words(tip.shown) === '');
  const bare = tips.filter(
    (tip) => words(tip.shown) !== '' && words(tip.shown) === words(tip.name),
  );
  const problems = [];
  if (silent.length > 0) {
    problems.push(
      `${silent.length} never showed: ${silent
        .slice(0, 4)
        .map((tip) => tip.testId ?? tip.name)
        .join(', ')}`,
    );
  }
  if (bare.length > 0) {
    problems.push(
      `${bare.length} say only their name: ${bare
        .slice(0, 4)
        .map((tip) => `${tip.testId ?? '?'} "${tip.shown}"`)
        .join(', ')}`,
    );
  }
  return problems.length === 0
    ? { ok: true, why: `${tips.length} tip(s), each saying why: "${tips[0].shown}"` }
    : { ok: false, why: problems.join('; ') };
}

/** A tooltip's own words: the layer's text with its key's words taken off its end. */
export function tipWords(text, key) {
  const said = String(text ?? '');
  const tail = String(key ?? '');
  return (tail !== '' && said.endsWith(tail) ? said.slice(0, -tail.length) : said).trim();
}

/**
 * ⛔ **The part of a window's reading that holds still on its own** — `first` and `second` are
 * two readings (flat `{ key: value }`) taken with nothing pressed between them; the keys whose
 * value moved anyway (a clock, a meter, a playhead) are left out. Answers `first` with only the
 * steady keys, for [`disabledVerdict`]'s `before`, and the steady keys for its `after`.
 */
export function steadyPart(first, second) {
  const keys = Object.keys(first ?? {}).filter(
    (key) => JSON.stringify(first[key]) === JSON.stringify(second?.[key]),
  );
  return { keys, reading: Object.fromEntries(keys.map((key) => [key, first[key]])) };
}

/** `reading` cut to `keys` — a key it does not hold read as `null`, so a loss shows. */
export function readingOf(reading, keys) {
  return Object.fromEntries(keys.map((key) => [key, reading?.[key] ?? null]));
}

/**
 * ⚠ Whether the pointer's own point on a control lands on it: `hit` the element
 * `elementFromPoint` found at the point (its test id and whether it is the control or inside it).
 */
export function pointLands(hit) {
  if (hit === null || hit === undefined) return 'nothing at its point';
  if (hit.inside === true) return true;
  return `${hit.testId ?? hit.tag ?? 'another element'} covers it`;
}

// ── (1) The windows reopen, ten times (TASK-430A) ─────────────────────────

/** A place in CSS pixels as the platform's physical pixels at `dpr`. */
export const physicalOf = (place, dpr) =>
  place === null || place === undefined
    ? null
    : {
        x: Math.round(place.x * dpr),
        y: Math.round(place.y * dpr),
        width: Math.round(place.width * dpr),
        height: Math.round(place.height * dpr),
      };

/**
 * ⚠ The top-level window of `candidates` (`{ handle, x, y, width, height }`, physical, as
 * `GetWindowRect` reads them) that is the one at `physical` — the nearest, within `slack` on
 * every edge — or `null`.
 */
export function pickWindow(candidates, physical, slack = 3) {
  if (!Array.isArray(candidates) || physical === null || physical === undefined) return null;
  let best = null;
  let bestOff = Infinity;
  for (const each of candidates) {
    const off = Math.max(
      ...['x', 'y', 'width', 'height'].map((key) => Math.abs(each[key] - physical[key])),
    );
    if (off <= slack && off < bestOff) {
      best = each;
      bestOff = off;
    }
  }
  return best;
}

/**
 * ⛔⛔ **WHETHER EVERY LAUNCH BROUGHT EVERY WINDOW BACK WHERE IT WAS LEFT** — TASK-430A's
 * intermittent window (one launch in six brought the Mixer back 100 px taller). `left` is each
 * window's place at the first quit (`{ mixer, room }`, CSS px), `launches` each relaunch's
 * reading (`{ lit: { mixer, room }, places: { mixer, room } }`), and `slack` the platform's own
 * pixel (1: a physical pixel at 150 % is two thirds of a CSS one, rounded). Answers each
 * launch's verdict and the run's. ⚠ No launch, or a window never placed at the quit, is never a
 * pass; a window not lit on a launch is a window that did not come back.
 */
export function reopenRuns(left, launches, ids, slack = 1) {
  if (!Array.isArray(launches) || launches.length === 0) {
    return { ok: false, each: [], why: 'no relaunch read' };
  }
  const each = launches.map((launch, at) => {
    const off = [];
    for (const id of ids) {
      if (launch?.lit?.[id] !== 'true') {
        off.push(`${id} not open (key ${launch?.lit?.[id] ?? 'unread'})`);
        continue;
      }
      const verdict = samePlace(left?.[id], launch?.places?.[id], slack);
      if (!verdict.ok) off.push(`${id} ${verdict.why}`);
    }
    return { launch: at + 1, ok: off.length === 0, why: off.join('; ') || 'every window as left' };
  });
  const bad = each.filter((launch) => !launch.ok);
  return {
    ok: bad.length === 0,
    each,
    why:
      bad.length === 0
        ? `${each.length} of ${each.length} launches: ${ids.join(' and ')} back to the pixel`
        : `${bad.length} of ${each.length} launches off: ${bad
            .slice(0, 3)
            .map((launch) => `launch ${launch.launch}: ${launch.why}`)
            .join(' | ')}`,
  };
}

/**
 * ⛔ **WHETHER EVERY QUIT STORED THE SAME PLACE** — `records` are `preferences.json`'s
 * `panelWindows` after each quit (Rust's own: physical pixels, the outer position and the inner
 * size), the first the place the probe left. ▶ 0.12.0's bad launch stored the Mixer 1650×986
 * where every other stored 1650×780. ⚠ A window not stored, or no quit read, is never a pass.
 */
export function recordsSteady(records, ids) {
  if (!Array.isArray(records) || records.length === 0) return { ok: false, why: 'no quit read' };
  const said = (place) =>
    place === null || place === undefined
      ? 'nothing'
      : `${place.width}×${place.height} at (${place.x}, ${place.y})`;
  const keys = ['x', 'y', 'width', 'height', 'maximized'];
  const off = [];
  for (const id of ids) {
    const first = records[0]?.[id];
    if (first === null || first === undefined) {
      off.push(`${id} not stored at the first quit`);
      continue;
    }
    records.forEach((record, at) => {
      const now = record?.[id];
      if (now === null || now === undefined || keys.some((key) => now[key] !== first[key])) {
        off.push(`${id} at quit ${at + 1}: ${said(now)}, not ${said(first)}`);
      }
    });
  }
  return off.length === 0
    ? {
        ok: true,
        why: `${records.length} quits, each storing ${ids.map((id) => `${id} ${said(records[0][id])}`).join(', ')}`,
      }
    : { ok: false, why: off.slice(0, 4).join(' | ') };
}

/**
 * ⚠ Places for the windows the probe leaves open at the quit — away from each window's own
 * default size, so a reset to the default can never pass for a window put back — fitted inside
 * the work area `screen` (`{ x, y, width, height }`, CSS px). Answers `{ mixer, room }`.
 */
export function placesToLeave(screen) {
  // ⚠ Multiples of 4 CSS px: whole physical pixels at 125, 150 and 175 % alike.
  const four = (n) => 4 * Math.floor(n / 4);
  const fit = (want) => {
    const width = four(Math.min(want.width, screen.width));
    const height = four(Math.min(want.height, screen.height));
    return {
      x: four(screen.x + Math.min(want.x, Math.max(0, screen.width - width))),
      y: four(screen.y + Math.min(want.y, Math.max(0, screen.height - height))),
      width,
      height,
    };
  };
  return {
    mixer: fit({ x: 64, y: 96, width: 1012, height: 576 }),
    room: fit({ x: Math.max(0, screen.width - 720), y: 120, width: 620, height: 704 }),
  };
}

/**
 * ⛔ **THE EDITOR'S WINDOW, AS RUST FIRST OPENS IT** — `crates/wavelyne-app/src/window.rs`'
 * `EDITOR_WINDOW_WIDTH` and `EDITOR_WINDOW_HEIGHT`, read from its source text `source`, as `{
 * width, height }` (logical px), or `null` where either is not there.
 */
export function editorWindowSize(source) {
  const read = (name) => {
    const found = new RegExp(`pub const ${name}: u32 = ([\\d_]+);`).exec(String(source ?? ''));
    return found === null ? null : Number(found[1].replaceAll('_', ''));
  };
  const width = read('EDITOR_WINDOW_WIDTH');
  const height = read('EDITOR_WINDOW_HEIGHT');
  return width === null || height === null ? null : { width, height };
}

/**
 * ⛔⛔ **WHETHER THE EDITOR'S WINDOW FIRST OPENED AT ITS SIZE** — TASK-398B, `probe-m4.mjs`'
 * `@layout.editor-window-size`: `editor` its window and `work` the work area as the page reads
 * them, `size` [`editorWindowSize`]'s (all CSS px at 100 %). Its size, or the work area's where
 * that is smaller, within `slack`. ⚠ No window or no size read is never a pass.
 */
export function editorWindowVerdict(editor, work, size, slack = 24) {
  const said = `${editor?.width} × ${editor?.height}, work area ${work?.width} × ${work?.height}`;
  if (editor === null || editor === undefined) return { ok: false, why: 'no Editor window read' };
  if (size === null || size === undefined) return { ok: false, why: 'window.rs gave no size' };
  const ok =
    Math.abs(editor.width - Math.min(size.width, work.width)) <= slack &&
    Math.abs(editor.height - Math.min(size.height, work.height)) <= slack;
  return { ok, why: `${said}; it opens at ${size.width} × ${size.height}` };
}

// ── (4) The four phases' flows ────────────────────────────────────────────

/**
 * The bars the zoom bar says it shows, from its `aria-valuetext` (*"Bars 3 to 11"*; a decimal
 * comma read as a point), as `{ from, to }` — or `null` where it says no two numbers.
 */
export function spanOf(valuetext) {
  const numbers = [...String(valuetext ?? '').matchAll(/-?\d+(?:[.,]\d+)?/g)].map((found) =>
    Number(found[0].replace(',', '.')),
  );
  if (numbers.length < 2 || !numbers.every(Number.isFinite)) return null;
  return { from: numbers[0], to: numbers[1] };
}

/**
 * ⛔⛔ **WHAT A GESTURE ON THE ZOOM BAR DID TO THE SPAN SHOWN** — TASK-437P: `before` and
 * `after` are [`spanOf`]'s readings, and `gesture` what was done: `end` (its right end dragged
 * out: the start held, the span longer), `start` (its left end dragged in: the end held, the
 * span shorter), `scroll` (the thumb dragged right, or ArrowRight: both ends later, the span
 * kept), `zoomIn` (shorter), `fit` (from bar 1, at least `songBars` long). ⚠ A reading missing
 * either side, or a span that did not move, is never a pass.
 */
export function zoomVerdict(gesture, before, after, { songBars = 1, tolerance = 0.51 } = {}) {
  if (before === null || before === undefined || after === null || after === undefined) {
    return { ok: false, why: 'the span was not read' };
  }
  const said = (span) => `bars ${span.from}–${span.to}`;
  const moved = `${said(before)} → ${said(after)}`;
  const width = (span) => span.to - span.from;
  const near = (a, b) => Math.abs(a - b) <= tolerance;
  let ok = false;
  switch (gesture) {
    case 'end':
      ok = near(after.from, before.from) && width(after) > width(before) + tolerance;
      break;
    case 'start':
      ok = near(after.to, before.to) && width(after) < width(before) - tolerance;
      break;
    case 'scroll':
      ok = after.from > before.from + tolerance && near(width(after), width(before));
      break;
    case 'zoomIn':
      ok = width(after) < width(before) - tolerance;
      break;
    case 'fit':
      ok = near(after.from, 1) && after.to - after.from + 1 >= songBars - tolerance;
      break;
    default:
      return { ok: false, why: `no gesture called ${gesture}` };
  }
  return { ok, why: moved };
}

/**
 * ⛔⛔ **WHETHER A PAINT STROKE LANDED AS LINKED COPIES ALONG ONE LANE** — TASK-437O: `before`
 * and `after` are `arrangement_clips`' answers either side, `track` the lane, `source` the
 * pattern picked, `lengthTicks` its length and `bar` the snap's cell. ⛔ At least `atLeast` new
 * clips, every one on the lane playing the pattern itself (a reference, never a copy), the first
 * on the snap, each the pattern's length after the one before. ⚠ Nothing new is never a pass.
 */
export function paintedRun({ before, after, track, source, lengthTicks, bar, atLeast = 1 }) {
  const had = new Set(before.map((clip) => clip.id));
  const fresh = after.filter((clip) => !had.has(clip.id)).sort((a, b) => a.startTick - b.startTick);
  if (fresh.length === 0) return { ok: false, clips: [], why: 'no clip landed' };
  const problems = [];
  const stray = fresh.filter((clip) => clip.trackId !== track || clip.sourceId !== source);
  if (stray.length > 0) {
    problems.push(
      `${stray.length} landed elsewhere or as another source: ${stray
        .slice(0, 3)
        .map((clip) => `${clip.trackId}/${clip.sourceId}@${clip.startTick}`)
        .join(', ')}`,
    );
  }
  if (fresh.length < atLeast) problems.push(`${fresh.length} of ${atLeast} copies`);
  if (bar > 0 && fresh[0].startTick % bar !== 0) {
    problems.push(`the first at tick ${fresh[0].startTick}, off the ${bar}-tick snap`);
  }
  for (let at = 1; at < fresh.length; at += 1) {
    const gap = fresh[at].startTick - fresh[at - 1].startTick;
    if (gap !== lengthTicks) {
      problems.push(`copy ${at + 1} ${gap} ticks after the one before, not ${lengthTicks}`);
      break;
    }
  }
  return problems.length === 0
    ? {
        ok: true,
        clips: fresh,
        why: `${fresh.length} linked cop${fresh.length === 1 ? 'y' : 'ies'} from tick ${fresh[0].startTick}, ${lengthTicks} apart`,
      }
    : { ok: false, clips: fresh, why: problems.join('; ') };
}

/** The parts a piano leans to its left hand (TASK-437J): the bass and the chords. */
const LEFT_PARTS = new Set(['bass', 'chords']);

/**
 * ⛔⛔ **WHETHER THE STAGE'S PIANO PLAYS EVERY PART, EACH IN ITS HAND** — TASK-437J: `events`
 * are `stage_get`'s `song.handPlan.events` (`{ part, hand }`), `wanted` the parts the ticked
 * tracks are (`melody`, `chords`, `bass`, `counter`). ⛔ Every wanted part played, and each
 * leaning to its side — the bass and the chords to the left hand, the melody and the counter to
 * the right — on at least `share` of its notes (a note two hands cannot reach may cross). ⚠ No
 * events is never a pass.
 */
export function handsVerdict(events, wanted, share = 0.9) {
  if (!Array.isArray(events) || events.length === 0) return { ok: false, why: 'no note planned' };
  const counts = new Map();
  for (const event of events) {
    const seen = counts.get(event.part) ?? { left: 0, right: 0 };
    if (event.hand === 'left') seen.left += 1;
    else if (event.hand === 'right') seen.right += 1;
    counts.set(event.part, seen);
  }
  const problems = [];
  const said = [];
  for (const part of wanted) {
    const seen = counts.get(part);
    if (seen === undefined || seen.left + seen.right === 0) {
      problems.push(`no ${part} played`);
      continue;
    }
    const side = LEFT_PARTS.has(part) ? 'left' : 'right';
    const ratio = seen[side] / (seen.left + seen.right);
    said.push(`${part} ${seen[side]}/${seen.left + seen.right} ${side}`);
    if (ratio < share) {
      problems.push(`${part} in the ${side} hand on ${Math.round(ratio * 100)} % of its notes`);
    }
  }
  const extra = [...counts.keys()].filter((part) => !wanted.includes(part));
  if (extra.length > 0) problems.push(`parts not ticked played: ${extra.join(', ')}`);
  return problems.length === 0
    ? { ok: true, why: said.join(', ') }
    : { ok: false, why: problems.join('; ') };
}

/**
 * ⛔ **Whether one part ticked alone is all the stage plays** — `parts` are `stage_get`'s
 * `song.arrangement.parts` (`{ kind, notes }`), `kind` the one part ticked. ⚠ Nothing played is
 * never a pass.
 */
export function aloneVerdict(parts, kind) {
  const playing = (parts ?? []).filter((part) => (part.notes?.length ?? 0) > 0);
  if (playing.length === 0) return { ok: false, why: 'nothing played' };
  const kinds = [...new Set(playing.map((part) => part.kind))];
  return kinds.length === 1 && kinds[0] === kind
    ? { ok: true, why: `${kind} alone, ${playing[0].notes.length} notes` }
    : { ok: false, why: `played ${kinds.join(', ')}, not ${kind} alone` };
}

/**
 * ⛔ **WHETHER *ADD A SCENE* TOOK THE CLIPS UNDER THE PLAYHEAD** — TASK-437S (b): `view` is
 * `launch_view`'s answer after the press, `track` a track with a clip under the playhead. ⛔ Its
 * first scene holds a slot for `track` with a clip in it. ⚠ No view, or no scene, is never a pass.
 */
export function sceneTook(view, track) {
  const scene = view?.scenes?.[0];
  if (scene === undefined) return { ok: false, why: 'no scene made' };
  const filled = (scene.slots ?? []).filter((slot) => slot.clip);
  // ⛔ R9-6: the row's being there is not the row's holding anything.
  const took = filled.some((slot) => slot.track === track);
  return {
    ok: took,
    why: `${filled.length} slots filled${took ? '' : `, none for ${track}`}`,
  };
}

/**
 * ⛔ **WHETHER A LAUNCH WAITED FOR THE BAR** — TASK-437S (b): `queued` is `launch_view`'s
 * track `queued` (`{ plays, clip, at }`) read as the slot was pressed while the song rolled,
 * `playhead` where it was then (ticks), `bar` a bar's length and `beat` the lead a rolling launch
 * keeps (`launch::boundary`: a beat; a quarter of the bar in 4/4). ⛔ Queued for the next bar line
 * after the playhead — never at once, never a bar late. ⚠ Nothing queued is never a pass.
 */
export function onTheBar(queued, playhead, bar, beat = bar / 4) {
  if (queued === null || queued === undefined) return { ok: false, why: 'nothing was queued' };
  if (!Number.isFinite(queued.at) || !Number.isFinite(playhead) || !(bar > 0)) {
    return { ok: false, why: 'no tick to judge' };
  }
  const next = Math.floor(playhead / bar) * bar + bar;
  if (queued.at % bar !== 0) return { ok: false, why: `queued at tick ${queued.at}, off the bar` };
  // ⚠ A press in a bar's last beat takes the bar after (the planner's lookahead) — ⛔ and only
  // there (R9-5): pressed earlier in the bar, the bar after the next is a bar late.
  const lastBeat = playhead + beat >= next;
  if (queued.at !== next && !(lastBeat && queued.at === next + bar)) {
    return {
      ok: false,
      why: `queued at ${queued.at}, the playhead at ${playhead}: not its next bar`,
    };
  }
  return {
    ok: true,
    why: `pressed at tick ${Math.round(playhead)}, queued for the bar at ${queued.at}`,
  };
}

/** A 16-bit PCM WAV's bytes, from channels of floats in −1…1. */
export function wav16(channels, rate) {
  const frames = channels[0]?.length ?? 0;
  const width = 2;
  const dataSize = frames * channels.length * width;
  const bytes = new Uint8Array(44 + dataSize);
  const view = new DataView(bytes.buffer);
  const tag = (at, text) => {
    for (let i = 0; i < 4; i += 1) bytes[at + i] = text.charCodeAt(i);
  };
  tag(0, 'RIFF');
  view.setUint32(4, bytes.byteLength - 8, true);
  tag(8, 'WAVE');
  tag(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, channels.length, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * channels.length * width, true);
  view.setUint16(32, channels.length * width, true);
  view.setUint16(34, 16, true);
  tag(36, 'data');
  view.setUint32(40, dataSize, true);
  let at = 44;
  for (let frame = 0; frame < frames; frame += 1) {
    for (const channel of channels) {
      const x = Math.max(-1, Math.min(1, channel[frame]));
      view.setInt16(at, Math.round(x * 32_767), true);
      at += width;
    }
  }
  return bytes;
}

/** A seeded generator (mulberry32): the same corpus every run. */
function seeded(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296;
  };
}

/**
 * ⛔ **THE PROBE'S OWN SOUNDS FOR FIND SIMILAR** — synthesized here, never a downloaded or a
 * library sound: a reference (a pitched pluck with a decaying envelope, two partials), its
 * variants (the same file byte for byte, quieter by 6 dB, two semitones up, a little longer) and
 * unrelated negatives (seeded noise bursts, a steady chord, a click train). Answers each as `{
 * name, kind, rate, channels }`; `kind` is `reference`, `variant` or `negative`.
 */
export function similarCorpus(rate = 44_100) {
  const random = seeded(0x4d375f31);
  const length = (seconds) => Math.round(seconds * rate);
  const pluck = (hz, gain, seconds, decay = 6) =>
    Float32Array.from({ length: length(seconds) }, (_, at) => {
      const t = at / rate;
      const env = Math.exp(-decay * t) * Math.min(1, t / 0.004);
      return Math.fround(
        gain * env * (0.7 * Math.sin(2 * Math.PI * hz * t) + 0.3 * Math.sin(4 * Math.PI * hz * t)),
      );
    });
  const reference = pluck(220, 0.8, 1.2);
  const semitones = (n) => 220 * 2 ** (n / 12);
  const noise = (seconds, gain) =>
    Float32Array.from({ length: length(seconds) }, (_, at) =>
      Math.fround(gain * (random() * 2 - 1) * Math.exp((-3 * at) / rate)),
    );
  const chord = (seconds) =>
    Float32Array.from({ length: length(seconds) }, (_, at) => {
      const t = at / rate;
      return Math.fround(
        0.25 *
          (Math.sign(Math.sin(2 * Math.PI * 523.25 * t)) +
            Math.sign(Math.sin(2 * Math.PI * 659.25 * t)) +
            Math.sign(Math.sin(2 * Math.PI * 783.99 * t))) *
          0.3,
      );
    });
  const clicks = (seconds) =>
    Float32Array.from({ length: length(seconds) }, (_, at) => (at % 4410 < 40 ? 0.9 : 0));
  return [
    { name: 'probe-pluck-a3.wav', kind: 'reference', rate, channels: [reference] },
    { name: 'probe-pluck-a3-copy.wav', kind: 'variant', rate, channels: [reference] },
    {
      name: 'probe-pluck-a3-quieter.wav',
      kind: 'variant',
      rate,
      channels: [reference.map((x) => Math.fround(x * 0.5))],
    },
    {
      name: 'probe-pluck-b3.wav',
      kind: 'variant',
      rate,
      channels: [pluck(semitones(2), 0.8, 1.2)],
    },
    { name: 'probe-pluck-a3-long.wav', kind: 'variant', rate, channels: [pluck(220, 0.8, 1.6)] },
    { name: 'probe-noise-1.wav', kind: 'negative', rate, channels: [noise(1.2, 0.6)] },
    { name: 'probe-noise-2.wav', kind: 'negative', rate, channels: [noise(0.8, 0.4)] },
    { name: 'probe-chord.wav', kind: 'negative', rate, channels: [chord(1.5)] },
    { name: 'probe-clicks.wav', kind: 'negative', rate, channels: [clicks(1.0)] },
  ];
}

/**
 * ⛔⛔ **WHETHER FIND SIMILAR RANKED THE REFERENCE'S OWN VARIANTS FIRST** — TASK-484: `results`
 * its answer's rows in its order, each `{ name, score, reason }` (the file's name, 0–100, a plain
 * reason), and `corpus` [`similarCorpus`]'s. ⛔ The byte-for-byte copy found, scored the highest;
 * every variant found ranked above every negative listed; every score inside 0–100 with a reason.
 * ⚠ No results, or the reference listed as like itself, is never a pass.
 */
export function similarRanked(results, corpus) {
  if (!Array.isArray(results) || results.length === 0) {
    return { ok: false, why: 'nothing listed as similar' };
  }
  const kindOf = new Map(corpus.map((each) => [each.name.toLowerCase(), each.kind]));
  const base = (name) =>
    String(name ?? '')
      .split(/[\\/]/)
      .at(-1)
      .toLowerCase();
  const rows = results.map((row) => ({ ...row, kind: kindOf.get(base(row.name)) ?? 'other' }));
  const problems = [];
  if (rows.some((row) => row.kind === 'reference'))
    problems.push('the reference listed as like itself');
  const bad = rows.filter(
    (row) =>
      !(Number.isFinite(row.score) && row.score >= 0 && row.score <= 100) ||
      String(row.reason ?? '').trim() === '',
  );
  if (bad.length > 0) {
    problems.push(`${bad.length} row(s) with no score in 0–100 or no reason: ${bad[0].name}`);
  }
  const copy = rows.findIndex((row) => base(row.name).endsWith('-copy.wav'));
  if (copy < 0) problems.push('the byte-for-byte copy not found');
  else if (rows.some((row) => row.score > rows[copy].score)) {
    problems.push(`the copy scored ${rows[copy].score}, under another`);
  }
  const lastVariant = rows.map((row) => row.kind).lastIndexOf('variant');
  const firstNegative = rows.findIndex((row) => row.kind === 'negative');
  if (firstNegative >= 0 && lastVariant > firstNegative) {
    problems.push(
      `a negative (${rows[firstNegative].name}) ranked above a variant (${rows[lastVariant].name})`,
    );
  }
  const variants = rows.filter((row) => row.kind === 'variant').length;
  return problems.length === 0
    ? {
        ok: true,
        why: `${variants} variant(s) first, ${rows.length - variants} after: ${rows
          .slice(0, 4)
          .map((row) => `${base(row.name)} ${row.score}`)
          .join(', ')}`,
      }
    : { ok: false, why: problems.join('; ') };
}

/**
 * ⚠ Whether a URL is reachable from another device on the network: an `http` URL whose host is
 * a private LAN address (10/8, 172.16/12, 192.168/16, 169.254/16 link-local) — never loopback.
 * Answers `{ ok, why, host, port }`.
 */
export function lanUrl(text) {
  let url;
  try {
    url = new URL(String(text ?? ''));
  } catch {
    return { ok: false, why: `not a URL: "${text}"`, host: null, port: null };
  }
  const host = url.hostname;
  const port = url.port === '' ? null : Number(url.port);
  const octets = host.split('.').map(Number);
  const v4 = octets.length === 4 && octets.every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
  if (!/^https?:$/.test(url.protocol))
    return { ok: false, why: `${url.protocol} is not HTTP`, host, port };
  if (!v4) return { ok: false, why: `${host} is not an IPv4 address on the LAN`, host, port };
  const [a, b] = octets;
  if (a === 127)
    return { ok: false, why: `${host} is loopback: no phone could reach it`, host, port };
  const lan =
    a === 10 ||
    (a === 172 && b >= 16 && b <= 31) ||
    (a === 192 && b === 168) ||
    (a === 169 && b === 254);
  return lan
    ? { ok: true, why: `${host}:${port ?? 80}`, host, port }
    : { ok: false, why: `${host} is not a private LAN address`, host, port };
}

/**
 * ⛔ **Whether a pairing's page answered the token and refused without it** — `withToken` and
 * `without` are the two answers' `{ status, body }` (`null` for no answer: the server was not
 * reached), and `token` the token. ⛔ With it: a 2xx. Without it: a 4xx, and the body never the
 * page's own (no token in it). ⚠ Either not reached is never a pass.
 */
export function tokenGuarded({ withToken, without, token }) {
  if (withToken === null || withToken === undefined) {
    return { ok: false, why: 'the page with the token was never reached' };
  }
  if (without === null || without === undefined) {
    return { ok: false, why: 'the page without the token was never reached' };
  }
  const problems = [];
  if (!(withToken.status >= 200 && withToken.status < 300)) {
    problems.push(`with the token it answered ${withToken.status}`);
  }
  if (!(without.status >= 400 && without.status < 500)) {
    problems.push(`without it it answered ${without.status}, not a refusal`);
  }
  if (token && String(without.body ?? '').includes(token))
    problems.push('the refusal carries the token');
  return problems.length === 0
    ? { ok: true, why: `with it ${withToken.status}, without it ${without.status}` }
    : { ok: false, why: problems.join('; ') };
}
