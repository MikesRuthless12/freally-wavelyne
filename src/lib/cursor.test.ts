/**
 * ⛔⛔ **THE FLEET'S CURSOR, A RING AND ITS DOT** — TASK-339 (owner, 2026-10-23):
 * a ring with a dot at its heart, the dot the hotspot and the ring trailing it,
 * a little bigger over something to press and a little smaller while pressed —
 * and only where the cursor would be the arrow or the hand. *"the up and down
 * arrow cursor or the "[" or "]" for the resizing of different notes … i want
 * those to stay"*.
 *
 * ▶ Ported from Freally Flipcopy's `src/lib/cursor.test.ts`, the reference
 * adoption, and pointed at Wavelyne's own stylesheets and entry. The kit itself
 * is `src/cursor-kit`, synced from `Freally Bugs/cursor-kit` and never edited
 * here (`check-cursor-kit.mjs`).
 *
 * ⛔ **The system's arrow and hand never show, not even for a frame** (the
 * owner: *"you can see the actual regular mouse cursor for a brief second"*).
 * Three things in this repository make that true, and each has a test below:
 * the mount runs at the entry before the first render; the arrow and the hand
 * are asked for in stylesheets, which the mount takes over before the pointer
 * reads them; and no inline style asks for either, because an inline one is
 * only hidden after it has shown.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  cursorKind,
  DOT,
  follow,
  HOVER,
  LINE,
  mountCursor,
  PRESS,
  PRESS_MIN_MS,
  reachOf,
  RING,
} from '../cursor-kit/cursor.js';
import { isTestFile, walk } from '../test/files';
import { stripComments, themeDeclarations } from '../styles/tokens.parse';

const SRC = join(__dirname, '..');

/** Ours: everything under `src/` but the two synced kits. */
const OURS = walk(SRC).filter((file) => !/[\\/](cursor-kit|ui-kit)[\\/]/.test(file));

const rel = (file: string): string => file.slice(SRC.length + 1).replaceAll('\\', '/');

/**
 * ⚠ jsdom has no pointer to ask about, and `src/test/setup.ts` answers `false`
 * to every media query — so `(any-pointer: fine)` reads as a touch screen and
 * the kit, correctly, does not mount. These tests are about a mouse.
 */
function withAMouse(): void {
  vi.spyOn(window, 'matchMedia').mockImplementation((query: string) => {
    const list: MediaQueryList = {
      matches: query === '(any-pointer: fine)',
      media: query,
      onchange: null,
      addListener: () => undefined,
      removeListener: () => undefined,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      dispatchEvent: () => false,
    };
    return list;
  });
}

/** No frame runs until the test runs it (each one asked is handed to `ask`), and none is cancelled. */
function holdFrames(ask: (frame: FrameRequestCallback) => number): void {
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation(ask);
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
}

describe('what the ring stands in for', () => {
  it('the arrow and the hand, nothing else', () => {
    for (const arrow of ['', 'none', 'default']) expect(cursorKind(arrow, false)).toBe('arrow');
    expect(cursorKind('auto', false)).toBe('arrow');
    expect(cursorKind('pointer', false)).toBe('hand');
    // a rule the ring took over asks for none, and says it was the hand or the arrow
    expect(cursorKind('none', false, 'hand')).toBe('hand');
    expect(cursorKind('none', false, 'arrow')).toBe('arrow');
    expect(cursorKind('ns-resize', false, 'hand')).toBe('native');
    // where typing goes, `auto` is the text cursor
    expect(cursorKind('auto', true)).toBe('native');
  });

  it('⛔ every cursor Wavelyne’s own stylesheets ask for, but the arrow and the hand, stays the system’s', () => {
    const asked = new Set<string>();
    for (const file of OURS.filter((f) => f.endsWith('.css'))) {
      for (const match of stripComments(readFileSync(file, 'utf8')).matchAll(
        /(?<![-\w])cursor\s*:\s*([^;!}]+)/g,
      )) {
        asked.add((match[1] ?? '').replace(/\s+/g, ' ').trim());
      }
    }
    // ⚠ The canary: the knob, the fader and the BPM field's up and down
    // (ns-resize), the ruler (ew-resize), the splitters, the blade, the pencil,
    // a device card's drag and the trim brackets' `[` `]` — if the scan stops
    // finding these, every assertion below passes over nothing.
    for (const known of [
      'ns-resize',
      'ew-resize',
      'col-resize',
      'row-resize',
      'crosshair',
      'cell',
      'grab',
      'grabbing',
      'not-allowed',
    ]) {
      expect(asked, known).toContain(known);
    }
    const brackets = [...asked].filter((value) => value.startsWith('url('));
    expect(brackets.length, 'the trim brackets').toBeGreaterThanOrEqual(2);

    for (const value of asked) {
      if (['default', 'pointer', 'auto', 'inherit', 'none'].includes(value)) continue;
      expect(cursorKind(value, false), value).toBe('native');
    }
  });
});

describe('its ink', () => {
  it('is Freally green from Wavelyne’s own tokens, in both themes, never the sites’ fallback', () => {
    const css = readFileSync(join(SRC, 'cursor-kit', 'cursor.css'), 'utf8');
    expect(css).toMatch(/var\(\s*--color-primary-ink\b/);
    for (const theme of ['dark', 'light'] as const) {
      expect(themeDeclarations(theme).has('--color-primary-ink'), theme).toBe(true);
    }
  });
});

describe('the mount, at the entry', () => {
  // ⛔ Read as text: importing `main.tsx` would boot the application.
  const entry = stripComments(readFileSync(join(SRC, 'main.tsx'), 'utf8')).replace(/\/\/.*$/gm, '');

  it('⛔ runs before the first render — before the preferences are even asked for', () => {
    const mount = entry.indexOf('mountCursor(');
    expect(mount, 'main.tsx never mounts the cursor').toBeGreaterThan(-1);
    expect(mount).toBeLessThan(entry.indexOf('loadPreferences()'));
    expect(mount).toBeLessThan(entry.indexOf('root.render('));
    // ⚠ The app's own reduced motion — the producer's *Reduce* as well as the system's
    expect(entry).toMatch(/mountCursor\(\{\s*reducedMotion\s*\}\)/);
  });

  it('brings its stylesheet, from the kit', () => {
    expect(entry).toContain("import './cursor-kit/cursor.css';");
    expect(entry).toContain("from './cursor-kit/cursor.js';");
  });
});

describe('the trail', () => {
  it('moving down and left, the dot sits in the ring’s lower left', () => {
    const ring = follow({ x: 0, y: 0 }, { x: -100, y: 100 }, 16, reachOf(1));
    // the ring lags up and to the right of the dot …
    expect(ring.x).toBeGreaterThan(-100);
    expect(ring.y).toBeLessThan(100);
    // … and moving up and right, the other way
    const back = follow({ x: 0, y: 0 }, { x: 100, y: -100 }, 16, reachOf(1));
    expect(back.x).toBeLessThan(100);
    expect(back.y).toBeGreaterThan(-100);
  });

  it('never lets the dot out of the ring, at any size', () => {
    for (const scale of [1, HOVER, PRESS, HOVER * PRESS]) {
      const reach = reachOf(scale);
      let ring = { x: 0, y: 0 };
      for (let i = 0; i < 200; i += 1) {
        const dot = { x: Math.sin(i) * 400, y: Math.cos(i * 1.7) * 300 };
        ring = follow(ring, dot, 16, reach);
        expect(Math.hypot(ring.x - dot.x, ring.y - dot.y)).toBeLessThanOrEqual(reach + 1e-9);
      }
      // the dot inside the ring's line, not on it
      expect(reach + DOT / 2 + LINE).toBeLessThanOrEqual((RING * scale) / 2 + 1e-9);
    }
  });

  it('trails alike at 60 Hz and 144 Hz', () => {
    const dot = { x: 6, y: -4 };
    const once = follow({ x: 0, y: 0 }, dot, 16, 100);
    const twice = follow(follow({ x: 0, y: 0 }, dot, 8, 100), dot, 8, 100);
    expect(twice.x).toBeCloseTo(once.x, 9);
    expect(twice.y).toBeCloseTo(once.y, 9);
  });
});

describe('on the page', () => {
  let frames: FrameRequestCallback[] = [];
  let clock = 0;
  let unmount = (): void => undefined;

  const box = (): Element => {
    const found = document.querySelector('.freally-cursor');
    if (found === null) throw new Error('no cursor on the page');
    return found;
  };
  const html = document.documentElement;
  const HIDE = 'data-freally-cursor-hide';

  /** Runs the frames asked for, `ms` apart, until none is asked. */
  function settle(ms = 16, most = 100): void {
    for (let i = 0; i < most && frames.length > 0; i += 1) {
      clock += ms;
      const due = frames;
      frames = [];
      for (const frame of due) frame(clock);
    }
  }

  function at(el: Element, x = 50, y = 50, pointerType?: string): void {
    const e = new MouseEvent('pointermove', { bubbles: true, clientX: x, clientY: y });
    if (pointerType !== undefined) Object.defineProperty(e, 'pointerType', { value: pointerType });
    el.dispatchEvent(e);
  }

  function made(markup: string): HTMLElement {
    const host = document.createElement('div');
    host.innerHTML = markup;
    document.body.append(host);
    return host.firstElementChild as HTMLElement;
  }

  beforeEach(() => {
    // ⚠ The fake timers first: they fake the frame clock too, and the spies
    // below have to sit on top of them.
    vi.useFakeTimers();
    withAMouse();
    frames = [];
    clock = 0;
    holdFrames((frame) => frames.push(frame));
    unmount = mountCursor({ reducedMotion: () => false });
  });

  afterEach(() => {
    unmount();
    document.body.replaceChildren();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it('puts one overlay on the body, hidden until a mouse moves, and the arrow already gone', () => {
    expect(document.querySelectorAll('.freally-cursor')).toHaveLength(1);
    expect(box().parentElement).toBe(document.body);
    expect(box().hasAttribute('data-shown')).toBe(false);
    expect(html.classList.contains('freally-cursor-on')).toBe(true);
    // mounting twice is the same cursor
    mountCursor();
    expect(document.querySelectorAll('.freally-cursor')).toHaveLength(1);
  });

  it('over a button: a little bigger; over a disabled one, not', () => {
    at(made('<button>Play</button>'));
    expect(box().hasAttribute('data-hover')).toBe(true);
    at(made('<button disabled>Record</button>'));
    expect(box().hasAttribute('data-hover')).toBe(false);
  });

  it('⛔ over a knob, the ruler or a text field: the system’s cursor stays', () => {
    at(made('<button>Mix</button>'));
    expect(box().hasAttribute('data-hover')).toBe(true);
    // ⚠ The pointer on the element that asks: jsdom does not inherit `cursor`
    // into a child the way a browser does.
    for (const markup of [
      // the knob and the fader are `role="slider"` asking for up and down
      '<div role="slider" style="cursor: ns-resize">120 BPM</div>',
      '<div style="cursor: ew-resize"></div>',
      '<input type="text" />',
      '<div data-cursor="native"><span>drawn</span></div>',
    ]) {
      const el = made(markup);
      const under = el.firstElementChild ?? el;
      at(under);
      expect(box().hasAttribute('data-native'), markup).toBe(true);
      expect(box().hasAttribute('data-hover'), markup).toBe(false);
      expect(under.hasAttribute(HIDE), markup).toBe(false);
    }
    at(made('<div></div>'));
    expect(box().hasAttribute('data-native')).toBe(false);
  });

  it('the dot is at the pointer; the ring trails it and never lets it out', () => {
    const ground = made('<div></div>');
    at(ground, 100, 100);
    settle();
    const dot = box().querySelector<HTMLElement>('.freally-cursor-dot');
    const ring = box().querySelector<HTMLElement>('.freally-cursor-ring');
    expect(dot?.style.transform).toBe('translate3d(100px, 100px, 0)');
    expect(ring?.style.transform).toBe('translate3d(100px, 100px, 0)');
    at(ground, 40, 160);
    expect(dot?.style.transform).toBe('translate3d(40px, 160px, 0)');
    clock += 16;
    frames.splice(0).forEach((frame) => frame(clock));
    const [x = NaN, y = NaN] = (ring?.style.transform.match(/-?[\d.]+(?=px)/g) ?? []).map(Number);
    // up and to the right of the dot: the dot in the ring's lower left
    expect(x).toBeGreaterThan(40);
    expect(y).toBeLessThan(160);
    expect(Math.hypot(x - 40, y - 160)).toBeLessThanOrEqual(reachOf(1) + 1e-6);
    settle();
    expect(ring?.style.transform).toBe('translate3d(40px, 160px, 0)');
    expect(frames).toHaveLength(0);
  });

  it('a click: a little smaller for at least PRESS_MIN_MS, then back', () => {
    const button = made('<button>Stop</button>');
    at(button);
    button.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true }));
    expect(box().hasAttribute('data-pressed')).toBe(true);
    button.dispatchEvent(new MouseEvent('pointerup', { bubbles: true }));
    expect(box().hasAttribute('data-pressed')).toBe(true);
    vi.advanceTimersByTime(PRESS_MIN_MS);
    expect(box().hasAttribute('data-pressed')).toBe(false);
  });

  it('a touch or a pen hands the cursor back to the system', () => {
    const ground = made('<div></div>');
    at(ground);
    at(ground, 50, 50, 'touch');
    expect(box().hasAttribute('data-shown')).toBe(false);
    expect(html.classList.contains('freally-cursor-on')).toBe(false);
  });
});

describe('never the system’s arrow or hand, not even for a frame', () => {
  const ASKED = '--freally-cursor-asked';
  let unmount = (): void => undefined;
  let sheet: HTMLStyleElement;

  const rule = (selector: string): CSSStyleRule => {
    const found = [...(sheet.sheet?.cssRules ?? [])]
      .flatMap((r) => (r instanceof CSSMediaRule ? [...r.cssRules] : [r]))
      .find((r) => (r as CSSStyleRule).selectorText === selector);
    if (found === undefined) throw new Error(`no rule ${selector}`);
    return found as CSSStyleRule;
  };

  beforeEach(() => {
    withAMouse();
    // ⚠ Wavelyne's own shapes: a hand on a button, an arrow on a disabled one,
    // the knob's up and down, the trim bracket's fallback.
    sheet = document.createElement('style');
    sheet.textContent = [
      '.wavelyne-strip-button { cursor: pointer; }',
      '.wavelyne-hard-button:disabled { cursor: default; }',
      '.loud { cursor: pointer !important; }',
      '.wavelyne-knob { cursor: ns-resize; }',
      '.wavelyne-arr-ruler { cursor: ew-resize; }',
      '@media (min-width: 1px) { .wavelyne-panel-button { cursor: pointer; } }',
    ].join('\n');
    document.head.append(sheet);
    holdFrames(() => 0);
    unmount = mountCursor({ reducedMotion: () => false });
  });

  afterEach(() => {
    unmount();
    sheet.remove();
    document.body.replaceChildren();
    vi.restoreAllMocks();
  });

  it('the stylesheets’ arrows and hands ask for none from the mount, and say what they were', () => {
    expect(rule('.wavelyne-strip-button').style.cursor).toBe('none');
    expect(rule('.wavelyne-strip-button').style.getPropertyValue(ASKED)).toBe('hand');
    expect(rule('.wavelyne-hard-button:disabled').style.cursor).toBe('none');
    expect(rule('.wavelyne-hard-button:disabled').style.getPropertyValue(ASKED)).toBe('arrow');
    // inside an @media too, and an !important one stays important
    expect(rule('.wavelyne-panel-button').style.cursor).toBe('none');
    expect(rule('.loud').style.cursor).toBe('none');
    expect(rule('.loud').style.getPropertyPriority('cursor')).toBe('important');
  });

  it('⛔ the knob’s up and down and the ruler’s edge are never touched', () => {
    expect(rule('.wavelyne-knob').style.cursor).toBe('ns-resize');
    expect(rule('.wavelyne-arr-ruler').style.cursor).toBe('ew-resize');
    expect(rule('.wavelyne-knob').style.getPropertyValue(ASKED)).toBe('');
  });

  it('unmounting puts every rule back', () => {
    unmount();
    unmount = () => undefined;
    expect(rule('.wavelyne-strip-button').style.cursor).toBe('pointer');
    expect(rule('.wavelyne-hard-button:disabled').style.cursor).toBe('default');
    expect(rule('.loud').style.getPropertyPriority('cursor')).toBe('important');
    expect(rule('.wavelyne-panel-button').style.cursor).toBe('pointer');
  });
});

/**
 * Every place in `source` an inline style asks for the arrow or the hand, as
 * `line: text`.
 *
 * ⚠ **Inline means the code, not a stylesheet**: a `style={{ cursor }}` object,
 * `el.style.cursor = …`, `setProperty('cursor', …)`, or `cursor: …` written
 * into a string of CSS. A `cursor:` key whose value names no arrow and no hand
 * — a history's `cursor: 1`, a resize edge — is not one.
 */
function inlineArrowsAndHands(source: string): string[] {
  // ⚠ Each block comment keeps its newlines, so the line named is the line in
  // the file; and a `//` after a colon or a quote is a URL or a string.
  const code = source
    .replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ''))
    .replace(/(^|[^:'"`])\/\/.*$/gm, '$1');
  const found: string[] = [];
  const ARROW_OR_HAND = /(?:^|[^\w-])(default|pointer|auto)(?![\w-])/;
  // Each pattern's last group is the value the cursor is set to.
  const SETS = [
    /\.style\.(cursor)\s*=\s*([^;\n]+)/g,
    /setProperty\(\s*(['"`])cursor\1\s*,\s*([^)]+)\)/g,
    // ⚠ A key, quoted or not, or CSS written into a string — but never a
    // `case 'cursor':` label (a room relay's wire verb is not a style) and
    // never `h.cursor`. The quote is matched in pairs, so `'cursor:pointer'`
    // inside a string of CSS is still read.
    /(?<!case\s+['"`]?)(?<![-\w.$])(['"`]?)cursor\1\s*:\s*([^,;}]+)/g,
  ];
  for (const pattern of SETS) {
    for (const match of code.matchAll(pattern)) {
      if (!ARROW_OR_HAND.test(match[2] ?? '')) continue;
      const line = code.slice(0, match.index).split('\n').length;
      found.push(`${line}: ${match[0].replace(/\s+/g, ' ').trim().slice(0, 80)}`);
    }
  }
  return found;
}

/**
 * ⛔ **The arrow and the hand are asked for in stylesheets, never inline** (the
 * owner's fleet rule, 2026-10-23). The kit takes over a stylesheet's arrow and
 * hand from the mount; an inline one is caught only by a per-element mark, a
 * frame late — the flash of the system's arrow the owner forbade. Every cursor
 * that means something (a resize edge, `grab`) may still be set inline.
 */
describe('the arrow and the hand, asked for', () => {
  it('the scan sees an inline arrow or hand in every shape it can be written', () => {
    // ⚠ The canary: a scan that matched nothing would pass the tree for ever.
    expect(inlineArrowsAndHands("<div style={{ cursor: 'pointer' }} />")).toHaveLength(1);
    expect(
      inlineArrowsAndHands('<b style={{\n  cursor: busy\n    ? "wait"\n    : "default" }} />'),
    ).toHaveLength(1);
    expect(inlineArrowsAndHands("el.style.cursor = 'auto';")).toHaveLength(1);
    expect(inlineArrowsAndHands("el.style.setProperty('cursor', 'pointer');")).toHaveLength(1);
    expect(inlineArrowsAndHands("host.setAttribute('style', 'cursor:pointer');")).toHaveLength(1);
    // …and none of what only looks like one
    expect(inlineArrowsAndHands("<div style={{ cursor: 'ns-resize' }} />")).toEqual([]);
    expect(inlineArrowsAndHands('const h = { entries, cursor: 1 };')).toEqual([]);
    expect(inlineArrowsAndHands("case 'cursor': {\n  default: break;\n}")).toEqual([]);
    expect(inlineArrowsAndHands("// cursor: 'pointer' in a comment")).toEqual([]);
    expect(inlineArrowsAndHands('el.style.cursor = defaultCursor;')).toEqual([]);
  });

  it('⛔ never in an inline style in Wavelyne’s own code', () => {
    const code = OURS.filter((file) => /\.(tsx?|jsx?|mjs)$/.test(file) && !isTestFile(file));
    expect(code.length, 'the scan found no source to read').toBeGreaterThan(100);
    const inline = code.flatMap((file) =>
      inlineArrowsAndHands(readFileSync(file, 'utf8')).map((hit) => `${rel(file)}:${hit}`),
    );
    expect(
      inline,
      'ask for the arrow or the hand in a stylesheet, where the cursor kit takes it over before the pointer reads it',
    ).toEqual([]);
  });
});
