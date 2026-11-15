/**
 * ⛔ **THE PURE VERDICTS OF PHASES M12 TO M14'S RELEASE-WINDOW PROBE** (`probe-m12-14.mjs`): the
 * command line, which devices a `--only` runs, whether a reading is a measurement or a dash, the
 * toggles' four looks, the fleet cursor over a control, a control's change read back from the
 * backend, the inventory of a face's controls, a feature's controls swept, the web view's
 * connections, the audio thread while the devices played, and the performance meter's figures.
 *
 * ▶ Nothing here opens a window or touches a page. The probe reads the window over CDP and hands
 * the readings in; these say PASS or FAIL and why, in a sentence. ⛔ Each is held in
 * `scripts/probe-sweep.test.mjs` against the vacuous pass: nothing read, nothing pressed, nothing
 * to compare is never a pass.
 */

// ── The command line ──────────────────────────────────────────────────────

/** ⛔ Light first, so every photograph leaves the window dark, as the run began. */
export const ALL_THEMES = ['light', 'dark'];

/**
 * ⛔ **The probe's command line**: `<out> [--only=<id,…>] [--themes=<theme,…>] [--outbound=<path>]
 * [--midi-to-effects] [--ids] [--port=<n>]`. Answers `{ out, only, themes, outbound, midiToEffects,
 * listIds, port }`, or
 * `{ error }`. ⚠ `--ids` (the ids it would drive, and nothing driven) needs no `<out>`.
 * `only` is `null` for the whole run. ⚠ The themes keep their run order (light, then dark)
 * whatever order they were asked in.
 */
export function parseProbeArgs(argv) {
  const options = { out: null, only: null, themes: [...ALL_THEMES], outbound: null, port: null };
  options.midiToEffects = false;
  options.listIds = false;
  options.nativeFrames = false;
  for (const arg of argv) {
    const [flag, value] = arg.split(/=(.*)/s, 2);
    if (!arg.startsWith('--')) {
      if (options.out !== null) return { error: `one <out>, not two: ${arg}` };
      options.out = arg;
    } else if (flag === '--only') {
      const ids = String(value ?? '')
        .split(',')
        .map((each) => each.trim().replace(/^@/, ''))
        .filter(Boolean);
      if (ids.length === 0) return { error: '--only takes coverage ids, comma-separated' };
      options.only = new Set(ids);
    } else if (flag === '--themes') {
      const asked = String(value ?? '')
        .split(',')
        .map((each) => each.trim())
        .filter(Boolean);
      const unknown = asked.filter((theme) => !ALL_THEMES.includes(theme));
      if (asked.length === 0 || unknown.length > 0) {
        return {
          error: `--themes takes ${ALL_THEMES.join(' and/or ')}, not ${unknown.join(', ')}`,
        };
      }
      options.themes = ALL_THEMES.filter((theme) => asked.includes(theme));
    } else if (flag === '--port') {
      const port = Number(value);
      if (!Number.isInteger(port) || port < 1024 || port > 65535) {
        return { error: '--port takes a port number, 1024 to 65535' };
      }
      options.port = port;
    } else if (flag === '--outbound') {
      if (!value) return { error: '--outbound takes the path of webview-outbound.mjs' };
      options.outbound = value;
    } else if (flag === '--midi-to-effects' && value === undefined) {
      options.midiToEffects = true;
    } else if (flag === '--ids' && value === undefined) {
      options.listIds = true;
    } else if (flag === '--native-frames' && value === undefined) {
      options.nativeFrames = true;
    } else {
      return { error: `unknown argument: ${arg}` };
    }
  }
  if (options.out === null && !options.listIds) return { error: 'name the <out> folder' };
  return options;
}

/**
 * ⛔ **Whether `--only` asks for something that names `ids`** — an id asked for, or an id's
 * own prefix (`devices.eq` runs every `devices.eq.*` check, `devices` every device). `only`
 * `null` is the whole run.
 */
export function selected(only, ids) {
  if (only === null || only === undefined) return true;
  return ids.some((id) => [...only].some((asked) => id === asked || id.startsWith(`${asked}.`)));
}

// ── A reading, a figure ───────────────────────────────────────────────────

/** Dashes, hyphens, minus signs and spaces: what a figure shows before its first reading. */
const ONLY_DASHES = /^[\s\-‐‑‒–—―−·.…]*$/u;

/**
 * ⛔ **Whether a reading reads as a measurement** — some text with a digit in it (a level, a
 * frequency, a percentage, a count), never empty and never the dash a figure wears before its
 * first reading. ⚠ A word alone (`Open`, `Sibilant`) is a reading too where `words` is set: a
 * light's state is measured as much as a level is.
 */
export function liveReading(text, { words = false } = {}) {
  const said = String(text ?? '').trim();
  if (ONLY_DASHES.test(said)) {
    return { ok: false, why: said === '' ? 'empty' : `"${said}", a dash` };
  }
  if (/\d/.test(said)) return { ok: true, why: `"${said.slice(0, 40)}"` };
  if (words && /\p{L}{2,}/u.test(said)) return { ok: true, why: `"${said.slice(0, 40)}"` };
  return { ok: false, why: `"${said.slice(0, 40)}", no figure in it` };
}

/**
 * ⛔ **Every figure read as a measurement** — `figures` are `{ testId, text, words? }` (`words`: a
 * state in words is a reading too). ⚠ None read is never a pass, and one dash is a figure the
 * backend never filled.
 */
export function figuresVerdict(figures, options = {}) {
  if (!Array.isArray(figures) || figures.length === 0) {
    return { ok: false, why: 'no figure read' };
  }
  const read = figures.map((figure) => ({
    ...figure,
    ...liveReading(figure.text, { words: figure.words ?? options.words ?? false }),
  }));
  const dashes = read.filter((figure) => !figure.ok);
  const said = read.map((figure) => `${figure.testId} ${figure.why}`).join(', ');
  return dashes.length === 0
    ? { ok: true, why: said }
    : {
        ok: false,
        why: `${dashes.map((figure) => `${figure.testId} ${figure.why}`).join(', ')} (of ${figures.length})`,
      };
}

// ── The toggles' four looks (TASK-678) ────────────────────────────────────

/** Two CSS colours as the engine serialised them, compared without their spaces. */
export function sameColor(a, b) {
  const plain = (colour) =>
    String(colour ?? '')
      .replace(/\s+/g, '')
      .toLowerCase();
  return plain(a) !== '' && plain(a) === plain(b);
}

/**
 * ⛔⛔ **WHETHER A TOGGLE WEARS ITS FOUR LOOKS** — the owner's rule (2026-10-23): off is gray at
 * rest (`--color-text-2`) and white under the pointer (`--color-text`); on is Freally green with
 * the pointer over it or not (`--color-primary-ink` as its ink, or a `--color-primary` fill).
 * `looks` are `{ offRest, offHover, onRest, onHover }`, each `{ color, background }` as the engine
 * computed them; `tokens` the same tokens computed the same way. ⚠ A look not read is never a
 * pass.
 */
export function toggleLookVerdict({ looks, tokens }) {
  const states = ['offRest', 'offHover', 'onRest', 'onHover'];
  const missing = states.filter((state) => !looks?.[state]?.color);
  if (missing.length > 0) return { ok: false, why: `not read: ${missing.join(', ')}` };
  if (!tokens?.gray || !tokens?.white || !tokens?.ink) {
    return { ok: false, why: 'the theme’s tokens were not read' };
  }
  const green = (look) =>
    sameColor(look.color, tokens.ink) ||
    (tokens.fill !== undefined && sameColor(look.background, tokens.fill));
  const wrong = [];
  if (!sameColor(looks.offRest.color, tokens.gray)) {
    wrong.push(`off at rest ${looks.offRest.color}, not gray ${tokens.gray}`);
  }
  if (!sameColor(looks.offHover.color, tokens.white)) {
    wrong.push(`off under the pointer ${looks.offHover.color}, not white ${tokens.white}`);
  }
  if (!green(looks.onRest)) {
    wrong.push(`on at rest ${looks.onRest.color} on ${looks.onRest.background}, not green`);
  }
  if (!green(looks.onHover)) {
    wrong.push(
      `on under the pointer ${looks.onHover.color} on ${looks.onHover.background}, not green`,
    );
  }
  return wrong.length === 0
    ? { ok: true, why: 'gray, white, green, green' }
    : { ok: false, why: wrong.join('; ') };
}

// ── The fleet cursor (TASK-677) ───────────────────────────────────────────

/** The cursors that mean something, which stay the system's (the fleet rule). */
const MEANINGFUL = new Set([
  'text',
  'vertical-text',
  'crosshair',
  'grab',
  'grabbing',
  'move',
  'col-resize',
  'row-resize',
  'ew-resize',
  'ns-resize',
  'nesw-resize',
  'nwse-resize',
  'e-resize',
  'w-resize',
  'n-resize',
  's-resize',
  'ne-resize',
  'nw-resize',
  'se-resize',
  'sw-resize',
  'zoom-in',
  'zoom-out',
  'not-allowed',
  'help',
  'copy',
  'alias',
  'cell',
  'context-menu',
]);

/**
 * ⛔⛔ **WHETHER THE FLEET CURSOR IS WHAT A CONTROL SHOWS** — `cursor` is the engine's computed
 * cursor on the control under the pointer, `typing` whether it takes typed text, and `box` the
 * kit's ring as read then (`{ present, shown, hover, native }`). ⛔ The system's arrow and hand
 * never show: the control asks for `none` (the ring draws), or for a cursor that means something,
 * which the kit leaves native. ⚠ No ring in the page is never a pass.
 */
export function cursorVerdict({ cursor, typing = false, box }) {
  if (box?.present !== true) return { ok: false, why: 'no .freally-cursor in the page' };
  const asked = String(cursor ?? '').trim();
  if (asked === 'none') {
    if (box.shown !== true) return { ok: false, why: 'cursor none, and the ring not shown' };
    return { ok: true, why: box.hover === true ? 'the ring, grown over it' : 'the ring' };
  }
  if (asked === 'auto' && typing) return { ok: true, why: 'the text cursor where typing goes' };
  if (MEANINGFUL.has(asked)) return { ok: true, why: `${asked}, which means something` };
  return {
    ok: false,
    why: `the system's ${asked === 'pointer' ? 'hand' : asked === '' ? 'cursor' : `${asked} (the arrow)`} shows`,
  };
}

// ── A change read back ────────────────────────────────────────────────────

/** Whether two readings are one value, within a share of the control's travel. */
export function near(a, b, span = 1) {
  if (typeof a !== 'number' || typeof b !== 'number') return false;
  return Math.abs(a - b) <= Math.max(1e-6, Math.abs(span) * 1e-3);
}

/**
 * ⛔ **WHICH STORED VALUES A MOVE CHANGED** — `before` and `after` are a device's controls by id
 * (`{ id: value }`, read through `device_panel`). Answers the ids that differ, in `after`'s order.
 */
export function changedIds(before, after) {
  if (before === null || after === null || before === undefined || after === undefined) return [];
  return Object.keys(after).filter((id) => !Object.is(before[id], after[id]));
}

/**
 * ⛔⛔ **WHETHER A CONTROL'S MOVE REACHED THE BACKEND** — `param` is the control's own stored
 * value's description where the probe knows it (`{ id, min, max }`), `want` the value the move
 * aimed at (`'min'`, `'max'`, a number, or `null` for "any change"), and `before`/`after` the
 * stored values around the move. ⚠ A move that changed nothing stored is never a pass, unless
 * `answered` says a command the control called answered (a face control that is not one of the
 * device's stored values, e.g. a table edit) and `moved` says the control itself shows the move —
 * or, for a control that names no stored value (`local`), the control shows the move or the view
 * opened `revealed` controls (a band chooser, a picture's switch: said as a view control).
 */
export function readBack({
  param = null,
  want = null,
  before,
  after,
  answered = [],
  moved = false,
  local = false,
  revealed = 0,
}) {
  const changed = changedIds(before, after);
  if (param !== null && param !== undefined) {
    const value = after?.[param.id];
    if (value === undefined) return { ok: false, changed, why: `${param.id} not in the answer` };
    const target =
      want === 'min'
        ? param.min
        : want === 'max'
          ? param.max
          : typeof want === 'number'
            ? want
            : null;
    if (target !== null) {
      return near(value, target, param.max - param.min)
        ? { ok: true, changed, why: `${param.id} = ${value}` }
        : { ok: false, changed, why: `${param.id} = ${value}, not ${target}` };
    }
    return changed.includes(param.id)
      ? { ok: true, changed, why: `${param.id} ${before?.[param.id]} → ${value}` }
      : { ok: false, changed, why: `${param.id} still ${value}` };
  }
  if (changed.length > 0) {
    return {
      ok: true,
      changed,
      why: changed
        .slice(0, 3)
        .map((id) => `${id} → ${after[id]}`)
        .join(', '),
    };
  }
  if (moved && answered.length > 0) {
    return { ok: true, changed, why: `answered by ${[...new Set(answered)].join(', ')}` };
  }
  // ⚠ A view's own control (a band chooser, a picture's switch) stores nothing and asks nothing:
  // what it shows of itself moving, or the view it opens, is its read-back.
  if (local && (moved || revealed > 0)) {
    return {
      ok: true,
      changed,
      view: true,
      why: `a view control: ${revealed > 0 ? `${revealed} control(s) revealed` : 'its own state moved'}`,
    };
  }
  return {
    ok: false,
    changed,
    why:
      answered.length > 0
        ? `answered by ${answered.join(', ')}, and nothing it shows moved`
        : 'nothing stored changed and no command answered',
  };
}

// ── The inventory ─────────────────────────────────────────────────────────

/**
 * ⛔⛔ **WHETHER EVERY INTERACTIVE CONTROL OF A FACE WAS WORKED** — `seen` are the keys of every
 * enabled control the sweep met in any view of the face (by role), `worked` those a step worked,
 * `skipped` a map of key → why it could not be worked here (a system dialog). ⚠ Nothing seen is
 * never a pass: a face with no control is a face that did not draw.
 */
export function inventoryVerdict({ seen, worked, skipped = new Map() }) {
  const all = [...new Set(seen ?? [])];
  if (all.length === 0) return { ok: false, untouched: [], why: 'no control seen' };
  const done = new Set(worked ?? []);
  const untouched = all.filter((key) => !done.has(key) && !skipped.has(key));
  const said = `${all.length - untouched.length - skipped.size} worked${skipped.size > 0 ? `, ${skipped.size} not workable here (said)` : ''}`;
  return untouched.length === 0
    ? { ok: true, untouched, why: `${all.length} controls: ${said}` }
    : {
        ok: false,
        untouched,
        why: `${untouched.length} of ${all.length} never worked: ${untouched.slice(0, 8).join(', ')}${untouched.length > 8 ? ', …' : ''}`,
      };
}

/**
 * ⛔ **WHETHER A FEATURE'S CONTROLS WERE SWEPT** — `pattern` picks the feature's stored values
 * by id from `params` (the device's ids), `worked` are the ids a step read back, `failed` those
 * whose read-back failed. ⚠ A pattern that matches no control is never a pass: the feature has
 * no control on this build.
 */
export function featureVerdict({ pattern, params, worked, failed = [], needs = [] }) {
  const ids = (params ?? []).filter((id) => pattern.test(id));
  if (ids.length === 0) return { ok: false, ids, why: `no control matches ${pattern}` };
  // ⚠ A feature of several parts has a control for each part, or the part is not built.
  const absent = needs.filter((need) => !ids.some((id) => need.test(id)));
  if (absent.length > 0) {
    return {
      ok: false,
      ids,
      why: `no control for ${absent.map(String).join(', ')} (${ids.length} for the rest)`,
    };
  }
  const done = new Set(worked ?? []);
  const bad = new Set(failed);
  const red = ids.filter((id) => bad.has(id));
  const missed = ids.filter((id) => !done.has(id) && !bad.has(id));
  if (red.length > 0)
    return { ok: false, ids, why: `read back wrong: ${red.slice(0, 6).join(', ')}` };
  if (missed.length > 0) {
    return {
      ok: false,
      ids,
      why: `${missed.length} of ${ids.length} not swept: ${missed.slice(0, 6).join(', ')}`,
    };
  }
  return { ok: true, ids, why: `${ids.length} controls swept and read back` };
}

// ── Nothing phones home (TASK-679A) ───────────────────────────────────────

/**
 * ⛔ **WHETHER THE WEB VIEW STAYED ON THIS MACHINE** — `report` is `webview-outbound.mjs`'s
 * `watch().stop()` answer (`{ samples, pids, connections, outbound }`). ⚠ No process watched or
 * no sample taken is never a pass.
 */
export function outboundVerdict(report) {
  if (!report || !(report.samples > 0)) return { ok: false, why: 'no sample taken' };
  if (!Array.isArray(report.pids) || report.pids.length === 0) {
    return { ok: false, why: 'no web view process found to watch' };
  }
  const outbound = report.outbound ?? [];
  const head = `${report.pids.length} process(es), ${report.samples} samples, ${report.connections?.length ?? 0} TCP connection(s)`;
  return outbound.length === 0
    ? { ok: true, why: `${head}, none outside loopback` }
    : {
        ok: false,
        why: `${head}; outside loopback: ${outbound
          .slice(0, 4)
          .map((row) => `pid ${row.pid} → ${row.remote} ${row.state ?? ''}`.trim())
          .join(', ')}`,
      };
}

// ── The audio thread while a phase's devices played ───────────────────────

/**
 * ⛔ **WHETHER THE AUDIO THREAD KEPT UP** — `samples` are `perf_reading`'s `audio.load` read while
 * the devices played (`{ meanUs, peakUs, budgetUs, blocks, late }`, each a window of its own).
 * ⚠ Fewer than `minimum` windows with blocks in them is no measurement.
 */
export function audioThreadVerdict(samples, minimum = 3) {
  const windows = (samples ?? []).filter((load) => load && load.blocks > 0 && load.budgetUs > 0);
  if (windows.length < minimum) {
    return { ok: false, why: `${windows.length} window(s) measured, under ${minimum}` };
  }
  const late = windows.reduce((sum, load) => sum + load.late, 0);
  const blocks = windows.reduce((sum, load) => sum + load.blocks, 0);
  const peak = Math.max(...windows.map((load) => load.peakUs / load.budgetUs));
  const mean = windows.reduce((sum, load) => sum + load.meanUs / load.budgetUs, 0) / windows.length;
  const said = `${windows.length} windows, ${blocks} blocks; mean ${(mean * 100).toFixed(1)} %, peak ${(peak * 100).toFixed(1)} % of the budget; ${late} late`;
  return late === 0 ? { ok: true, why: said } : { ok: false, why: said };
}

// ── The performance meter (TASK-638) ──────────────────────────────────────

/**
 * ⛔ **WHETHER ONE BOX SITS TO THE LEFT OF ANOTHER ON ONE ROW** — the performance meter and the
 * panel buttons, `{ x, y, width, height }` each. ⚠ A box not drawn is never a pass.
 */
export function leftOf(left, right, slack = 2) {
  if (!left || !right)
    return { ok: false, why: `${left ? 'the right box' : 'the left box'} not drawn` };
  const rowsMeet = left.y < right.y + right.height && right.y < left.y + left.height;
  const before = left.x + left.width <= right.x + slack;
  const said = `ends at ${Math.round(left.x + left.width)}, the next starts at ${Math.round(right.x)}`;
  if (!rowsMeet)
    return { ok: false, why: `not on one row (${Math.round(left.y)} and ${Math.round(right.y)})` };
  return before ? { ok: true, why: said } : { ok: false, why: `overlaps: ${said}` };
}

/**
 * ⛔ **WHETHER THE HEAVIEST TRACKS LIST WHAT IS PLAYING** — `items` are the detail's rows
 * (`{ name }`), `sounding` how many tracks were playing, `most` the list's length (five). ⚠ None
 * listed is never a pass; more than `most` is the list overflowing.
 */
export function heaviestVerdict({ items, sounding, most = 5 }) {
  if (!Array.isArray(items) || items.length === 0) return { ok: false, why: 'none listed' };
  const want = Math.min(most, sounding);
  if (items.length > most) return { ok: false, why: `${items.length} listed, over ${most}` };
  if (items.length < want) return { ok: false, why: `${items.length} listed of ${want} playing` };
  return { ok: true, why: `${items.length}: ${items.map((item) => item.name).join(', ')}` };
}

// ── No words over a control (the owner, 2026-11-14) ───────────────────────

/** A box as `getBoundingClientRect` gives it: `{ x, y, width, height }`. */
const right = (box) => box.x + box.width;
const bottom = (box) => box.y + box.height;

/**
 * ⛔ **WHETHER TWO BOXES CROSS** — by more than `tolerance` pixels on both axes. ⚠ Two boxes that
 * only touch, or share a pixel's edge, do not cross.
 */
export function boxesCross(a, b, tolerance = 1) {
  if (!a || !b) return false;
  const across = Math.min(right(a), right(b)) - Math.max(a.x, b.x);
  const down = Math.min(bottom(a), bottom(b)) - Math.max(a.y, b.y);
  return across > tolerance && down > tolerance;
}

/**
 * ⛔ **WHETHER A BOX POKES OUT OF ITS PANEL** — sideways, by more than `tolerance` pixels. ⚠ Only
 * sideways: a panel that scrolls down is a panel, and the page says which ones scroll.
 */
export function pokesOut(box, panel, tolerance = 1) {
  if (!box || !panel) return false;
  return box.x < panel.x - tolerance || right(box) > right(panel) + tolerance;
}

/** A hit, said in one line: what crossed what, and where. */
export function hitSaid(hit) {
  const at = (box) =>
    `${Math.round(box.x)},${Math.round(box.y)} ${Math.round(box.width)}×${Math.round(box.height)}`;
  const one = (part) =>
    `${part.kind} ${part.id}${part.text ? ` "${part.text}"` : ''} [${at(part.rect)}]`;
  return hit.why === 'crosses'
    ? `${one(hit.a)} crosses ${one(hit.b)}`
    : `${one(hit.a)} ${hit.why === 'clipped' ? 'is cut off by' : 'pokes out of'} ${hit.b.id} [${at(hit.b.rect)}]`;
}

/**
 * ⛔⛔ **WHETHER A PANEL HAS NO WORDS OVER A CONTROL** — `reading` is what the page found
 * (`{ boxes, hits }`: how many text and control boxes it measured, and each crossing, clipping or
 * poking out). ⚠ A panel not found, or with no box at all, is never a pass.
 */
export function overlapVerdict(reading) {
  if (reading === null || reading === undefined) return { ok: false, why: 'not found' };
  if (!(reading.boxes > 0)) return { ok: false, why: 'no text or control measured' };
  const hits = reading.hits ?? [];
  return hits.length === 0
    ? { ok: true, why: `${reading.boxes} text and control boxes, none crossing` }
    : {
        ok: false,
        why: `${hits.length} hit(s) in ${reading.boxes} boxes: ${hits.slice(0, 3).map(hitSaid).join(' | ')}`,
      };
}

/**
 * ⛔ **WHETHER EVERY BOX HAS AIR BEFORE ITS WORDS** — `gaps` are `{ id, text, gap }` (the pixels
 * between a checkbox's or radio's box and its words), `least` the air it must have. ⚠ None
 * measured is never a pass; a box whose words were not found is a fail.
 */
export function gapsVerdict(gaps, least = 6) {
  if (!Array.isArray(gaps) || gaps.length === 0) return { ok: false, why: 'no box measured' };
  const close = gaps.filter((each) => typeof each.gap !== 'number' || each.gap < least);
  const said = (each) =>
    `${each.id ?? '?'} "${each.text ?? ''}" ${typeof each.gap === 'number' ? `${each.gap.toFixed(1)} px` : 'no words found'}`;
  return close.length === 0
    ? { ok: true, why: `${gaps.length} box(es): ${gaps.map(said).join(', ')}` }
    : {
        ok: false,
        why: `${close.length} of ${gaps.length} under ${least} px: ${close.slice(0, 5).map(said).join(', ')}`,
      };
}

/**
 * ⛔⛔ **EVERY CROSSING IN A PANEL** — `boxes` are what the page measured, each `{ kind ('text' or
 * 'control'), id, text, rect, shown, path, clip }`: `shown` what of `rect` is on screen (cut by
 * every part that clips or scrolls), `path` its place in the panel's tree (`0/3/1`, a
 * text's `0/3/1#t0`), so a box inside another (a button's own words, a radio in its group) is
 * never said to cross it; `clip` the box that bounds it (`{ kind: 'root' | 'clip' | 'scroll',
 * rect, ellipsis }`). Answers each hit, `{ why: 'crosses' | 'clipped' | 'outside', a, b }`.
 * ⚠ A box in a scrolling part is never "outside"; a word cut off by a part that ends in an
 * ellipsis is the part's design, not a hit.
 */
export function overlapHits({ boxes, root, tolerance = 1, most = 200 }) {
  const hits = [];
  const inside = (outer, inner) =>
    inner === outer || inner.startsWith(`${outer}/`) || inner.startsWith(`${outer}#`);
  for (let i = 0; i < boxes.length && hits.length < most; i += 1) {
    const a = boxes[i];
    for (let j = i + 1; j < boxes.length && hits.length < most; j += 1) {
      const b = boxes[j];
      if (inside(a.path, b.path) || inside(b.path, a.path)) continue;
      // ⚠ Two lines of one text are one text; copies of the same words in one part, stacked on
      // purpose (a wordmark drawn in layers), are one picture.
      if (
        a.kind === 'text' &&
        b.kind === 'text' &&
        (a.path === b.path || (a.id === b.id && a.text === b.text))
      ) {
        continue;
      }
      // ⚠ What shows of each, where the page says (an ellipsis's line is cut to what shows).
      if (boxesCross(a.shown ?? a.rect, b.shown ?? b.rect, tolerance)) {
        hits.push({ why: 'crosses', a, b });
      }
    }
  }
  for (const box of boxes) {
    if (hits.length >= most) break;
    const clip = box.clip ?? { kind: 'root', rect: root };
    if (clip.kind === 'scroll') continue;
    if (clip.kind === 'clip') {
      if (!clip.ellipsis && box.kind === 'text' && pokesOut(box.rect, clip.rect, tolerance)) {
        hits.push({ why: 'clipped', a: box, b: { id: clip.id ?? 'its part', rect: clip.rect } });
      }
      continue;
    }
    if (pokesOut(box.rect, root, tolerance)) {
      hits.push({ why: 'outside', a: box, b: { id: 'its panel', rect: root } });
    }
  }
  return hits;
}

// ── Every knob of the generic grid named (the owner, 2026-11-14) ──────────

/**
 * ⛔ **WHETHER THE GENERIC GRID NAMES WHAT IT SHOWS** (`@devices.grid-named`): `knobs` are each
 * knob's cell as read (`{ id, label, name, readout, under }`: its own accessible name, the name
 * drawn in its cell, its readout, and whether the name sits under the readout), `choices` each
 * dropdown's (`{ id, label, above }`: its name, and whether it sits above the box). ⚠ A grid with
 * nothing read is never a pass.
 */
export function gridNamedVerdict({ knobs = [], choices = [] }) {
  if (knobs.length + choices.length === 0) return { ok: false, why: 'no knob or dropdown read' };
  const wrong = [];
  for (const knob of knobs) {
    if (!knob.name) wrong.push(`${knob.id}: no name drawn`);
    else if (knob.label && knob.name.trim() !== knob.label.trim()) {
      wrong.push(`${knob.id}: drawn "${knob.name}", named "${knob.label}"`);
    } else if (!String(knob.readout ?? '').trim()) wrong.push(`${knob.id}: no value shown`);
    else if (knob.under !== true) wrong.push(`${knob.id}: its name is not under its value`);
  }
  for (const choice of choices) {
    if (!String(choice.label ?? '').trim()) wrong.push(`${choice.id}: no name`);
    else if (choice.above !== true) wrong.push(`${choice.id}: its name is not above it`);
  }
  const said = `${knobs.length} knob(s) named under their values, ${choices.length} dropdown(s) named above`;
  return wrong.length === 0
    ? { ok: true, why: said }
    : { ok: false, why: `${wrong.length} wrong: ${wrong.slice(0, 5).join('; ')}` };
}
