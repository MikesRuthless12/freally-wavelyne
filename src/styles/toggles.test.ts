/**
 * ⛔⛔ **EVERY TOGGLE: GRAY OFF, WHITE UNDER THE POINTER, GREEN ON** — TASK-340
 * (owner, 2026-10-23, for every Freally app): *"it should be white when it is
 * off and the cursor is over it and green when it is toggled on when the cursor
 * is over it and green when the cursor isn't over it and its toggled on and
 * gray when its toggled off when the mouse cursor isn't over it"*.
 *
 * ▶ Ported from Freally Flipcopy's `src/styles/toggles.test.ts`, the
 * reference, and pointed at Wavelyne's stylesheets. Every rule that draws a
 * toggle on (`[aria-pressed='true']`, `[aria-checked='true']`, `[data-on]`) is
 * Freally green — `--color-primary-ink`, or a `--color-primary` fill — and
 * never the signal colour or gold; and it outranks every hover rule that can
 * reach the same element, **through a `:hover` selector of its own** (the
 * owner's rule: *"give it its own `:hover` selector"*), so a toggle switched on
 * under the pointer turns green there and then. Off, it is gray at rest and
 * white under the pointer.
 *
 * ⚠ **The hardware set's art keeps its own lit state** and is not read here:
 * the playbook's Blender-rendered controls (`ART` below) draw on and off in
 * their own renders.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { isTestFile, walk } from '../test/files';
import { stripComments } from './tokens.parse';

const SRC = join(__dirname, '..');
const FILES = walk(SRC).filter((file) => !/[\\/](cursor-kit|ui-kit)[\\/]/.test(file));

/**
 * ⛔ The hardware set (owner, 2026-10-06: the same Blender-rendered controls in
 * every Freally app). Each draws its on state in its own render, so none is
 * held to the toggles' look — and each is named, so a toggle that is NOT art
 * cannot hide in the same stylesheet.
 */
const ART = new Set([
  // the on/off switch: the playbook's pill track and knob, on or off
  'wavelyne-toggle',
  // the command key: the rendered key, its label lit in the green ink
  'wavelyne-hard-button',
  // M, S, R, I and every LED key: the rendered key's lit LED, and its letter
  'wavelyne-hard-toggle',
  // a device's switch: the set's rendered lamp, lit green (2026-11-17, `lamp.test.ts`)
  'wavelyne-lamp-toggle',
  // the meter's clip latch: a red light, because 0 dBFS is what it measures
  'wavelyne-meter-clip',
]);

const ON = /\[aria-pressed='true'\]|\[aria-checked='true'\]|\[data-on(?:='true')?\]/;
const GREEN = /var\(--color-primary(?:-ink)?\)/;
/** ⛔ The owner: *"Never the signal colour, never gold."* */
const NEVER = /var\(--color-(?:signal|warning)\)/;
const GRAY = 'var(--color-text-2)';
const WHITE = 'var(--color-text)';
const PAINT = ['color', 'background', 'background-color', 'border-color'];

interface Rule {
  file: string;
  at: number;
  selector: string;
  decls: Map<string, string>;
}

/** A selector list split at its top-level commas. */
function splitList(list: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < list.length; i += 1) {
    if (list[i] === '(') depth += 1;
    else if (list[i] === ')') depth -= 1;
    else if (list[i] === ',' && depth === 0) {
      out.push(list.slice(start, i).trim());
      start = i + 1;
    }
  }
  out.push(list.slice(start).trim());
  return out.filter(Boolean);
}

/**
 * Every style rule of every stylesheet, one per selector.
 *
 * ⚠ `url(…)` is emptied first: the trim brackets' cursors are SVG written into
 * a data URI, and a `;` or a brace in one is not the end of a declaration.
 */
const RULES: Rule[] = FILES.filter((file) => file.endsWith('.css')).flatMap((file) =>
  [
    ...stripComments(readFileSync(file, 'utf8'))
      .replace(/url\((?:[^()'"]|'[^']*'|"[^"]*")*\)/g, 'url()')
      .matchAll(/([^{}]+)\{([^{}]*)\}/g),
  ]
    .filter((m) => !(m[1] ?? '').trim().startsWith('@'))
    .flatMap((m) => {
      const decls = new Map<string, string>();
      for (const declaration of (m[2] ?? '').split(';')) {
        const [property = '', value = ''] = declaration.split(/:(.*)/s).map((s) => s.trim());
        if (property !== '' && value !== '') decls.set(property, value);
      }
      return splitList(m[1] ?? '').map((selector) => ({ file, at: m.index, selector, decls }));
    }),
);

const compare = (a: readonly number[], b: readonly number[]): number =>
  (a[0] ?? 0) - (b[0] ?? 0) || (a[1] ?? 0) - (b[1] ?? 0) || (a[2] ?? 0) - (b[2] ?? 0);

/** CSS specificity as [ids, classes/attributes/pseudo-classes, types], for the selectors these sheets use. */
function specificity(selector: string): [number, number, number] {
  const sum: [number, number, number] = [0, 0, 0];
  let s = selector.replace(/:where\((?:[^()]|\([^()]*\))*\)/g, '');
  s = s.replace(/:(?:not|is|has)\(((?:[^()]|\([^()]*\))*)\)/g, (_, inner: string) => {
    const most = splitList(inner)
      .map(specificity)
      .reduce<[number, number, number]>((a, b) => (compare(a, b) >= 0 ? a : b), [0, 0, 0]);
    sum[0] += most[0];
    sum[1] += most[1];
    sum[2] += most[2];
    return '';
  });
  sum[1] += (s.match(/\[[^\]]*\]/g) ?? []).length;
  s = s.replace(/\[[^\]]*\]/g, '');
  sum[0] += (s.match(/#[\w-]+/g) ?? []).length;
  sum[1] += (s.match(/\.[\w-]+|:(?!:)[\w-]+/g) ?? []).length;
  sum[2] += (s.match(/(?:^|[\s>+~])[a-z][\w-]*|::[\w-]+/gi) ?? []).length;
  return sum;
}

/** The last compound of a selector: the element it styles. */
const subject = (selector: string): string =>
  selector.split(/\s*[\s>+~]\s*(?![^(]*\))/).pop() ?? '';
const classes = (compound: string): string[] =>
  [...compound.replace(/\([^)]*\)/g, '').matchAll(/\.([\w-]+)/g)].map((m) => m[1] ?? '');

/** Which classes the components put on one element together (`className="a b"`). */
const TOGETHER = new Map<string, Set<string>>();
for (const file of FILES.filter((f) => f.endsWith('.tsx') && !isTestFile(f))) {
  for (const m of readFileSync(file, 'utf8').matchAll(/className=\{?["'`]([^"'`]+)["'`]/g)) {
    const names = (m[1] ?? '')
      .replace(/\$\{[^}]*\}/g, ' ')
      .split(/\s+/)
      .filter(Boolean);
    for (const name of names) {
      const set = TOGETHER.get(name) ?? new Set<string>([name]);
      for (const other of names) set.add(other);
      TOGETHER.set(name, set);
    }
  }
}

/**
 * ⛔ **A fold is a toggle** (TASK-678; the fleet rule names folds): a button that opens and shuts
 * what it heads — `aria-expanded` with no popup (a menu or a list box is a choice, not a toggle)
 * — draws open as on. Each fold element's classes, read from the components; the kit's icon
 * button wears its cap.
 */
const FOLD = /\[aria-expanded='true'\]/;
const FOLD_ELEMENTS = FILES.filter((f) => f.endsWith('.tsx') && !isTestFile(f)).flatMap((file) =>
  [
    ...readFileSync(file, 'utf8').matchAll(
      /<(\w+)\b((?:=>|[^>])*?)aria-expanded=\{[^}]*\}((?:=>|[^>])*)>/gs,
    ),
  ].flatMap((m) => {
    const attributes = (m[2] ?? '') + (m[3] ?? '');
    if (/aria-haspopup|role="combobox"/.test(attributes)) return [];
    const found = /className=(?:"([^"]+)"|\{`([^`]+)`\}|\{'([^']+)'\})/.exec(attributes);
    const names =
      m[1] === 'IconButton'
        ? ['wavelyne-kit-cap']
        : (found?.[1] ?? found?.[2] ?? found?.[3] ?? '')
            .split(/\s+/)
            .filter((name) => name !== '' && !name.includes('${'));
    return names.length === 0 ? [] : [{ file: file.slice(SRC.length + 1), classes: names }];
  }),
);
const FOLDS = new Set(FOLD_ELEMENTS.flatMap((fold) => fold.classes));
/** On, as a toggle draws it: pressed, checked, a drawn `data-on`, or a fold open. */
const isOn = (compound: string): boolean =>
  ON.test(compound) || (FOLD.test(compound) && classes(compound).some((c) => FOLDS.has(c)));

const isArt = (r: Rule): boolean => classes(subject(r.selector)).some((c) => ART.has(c));
const onRules = RULES.filter((r) => isOn(subject(r.selector)) && !isArt(r));
const where = (r: Rule): string =>
  `${r.file.slice(SRC.length + 1).replaceAll('\\', '/')}: ${r.selector}`;

/** The classes that can sit on the same element as the on rule's. */
const besideOf = (on: Rule): Set<string> =>
  new Set(classes(subject(on.selector)).flatMap((c) => [...(TOGETHER.get(c) ?? [c])]));

/** Every hover rule (not itself an on rule) that can reach the toggle `on` draws. */
const hoversOf = (on: Rule): Rule[] => {
  const beside = besideOf(on);
  return RULES.filter((hover) => {
    const what = subject(hover.selector);
    if (!/:hover/.test(what) || isOn(what)) return false;
    const theirs = classes(what);
    return theirs.length > 0 && theirs.every((c) => beside.has(c));
  });
};

/** The toggle classes: every class an on rule's subject carries. */
const TOGGLES = [...new Set(onRules.flatMap((r) => classes(subject(r.selector))))];

describe('a toggle that is on', () => {
  it('reads real rules', () => {
    // ⚠ The canary: the titlebar's regions, the tools, the transport and the
    // metronome, the editors' tools, the drum steps, the preview's direction
    // and loop, the browser's chips, and the rack's fold. If the parse stops
    // finding these, every assertion below passes over nothing.
    expect(onRules.length).toBeGreaterThan(8);
    for (const known of [
      // ⚠ THE LAYOUT PASS (TASK-437I): the titlebar's regions are the kit's icon toggles now —
      // its cap, which every icon toggle of the pass wears.
      'wavelyne-kit-cap',
      'wavelyne-strip-button',
      'wavelyne-transport-button',
      'wavelyne-transport-beat',
      'wavelyne-roll-button',
      'wavelyne-drums-cell',
      // ⚠ THE LAYOUT PASS (TASK-437I): the preview's Loop and the browser's star are the kit's icon
      // toggles now (its cap above); the preview's direction and the pitch-mod pills its segmented
      // switch, the family and part pills its multi-select dropdowns — no class of their own here.
      // ⚠ THE LAYOUT PASS (TASK-437I): the rack's Collapse is the kit's icon toggle now, its cap
      // above; the envelope editor's A/B the kit's segmented switch (its envelopes stay below).
      // ⛔ TASK-378, stage 2: the envelope editor's envelope segments
      'wavelyne-envelope-pick',
      // ⛔ TASK-638: the titlebar performance meter's ▾ — open is on (a drawn `data-on`).
      'wavelyne-perf-toggle',
      // ⚠ Phase M5's lessons' switches (Read Aloud, Listen, Monitor, Show me's Loop) are the
      // hardware set's rendered switch, `wavelyne-toggle` (ART above), since 425.2 — no class of
      // their own to read here (`components/lessons/lessons.css.test.ts`).
    ]) {
      expect(TOGGLES, known).toContain(known);
    }
  });

  it('⛔ is Freally green, never the signal colour or gold', () => {
    const wrong: string[] = [];
    for (const r of onRules) {
      const painted = PAINT.filter((p) => r.decls.has(p));
      if (painted.length === 0) continue;
      if (!painted.some((p) => GREEN.test(r.decls.get(p) ?? '')))
        wrong.push(`${where(r)}: no green`);
      for (const p of painted) {
        if (NEVER.test(r.decls.get(p) ?? '')) wrong.push(`${where(r)}: ${p} ${r.decls.get(p)}`);
      }
      // ⚠ Its words or glyph are the green ink — or the kit's ink on a green fill.
      const ink = r.decls.get('color');
      const fill = r.decls.get('background') ?? r.decls.get('background-color') ?? '';
      const onFill = ink === 'var(--color-on-primary)' && GREEN.test(fill);
      if (ink !== undefined && ink !== 'var(--color-primary-ink)' && !onFill) {
        wrong.push(`${where(r)}: color ${ink}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it('⛔ stays green under the pointer: its own `:hover` outranks every hover that reaches it', () => {
    const lost: string[] = [];
    for (const on of onRules) {
      const painted = PAINT.filter((p) => on.decls.has(p));
      // the same toggle's on rule, any of its selectors — the `:hover` one among them
      const mine = onRules.filter(
        (r) =>
          r.file === on.file &&
          r.at === on.at &&
          r.decls === on.decls &&
          /:hover/.test(subject(r.selector)),
      );
      for (const hover of hoversOf(on)) {
        const shared = painted.filter((p) => hover.decls.has(p));
        if (shared.length === 0) continue;
        const wins = mine.some((r) => {
          const order = compare(specificity(r.selector), specificity(hover.selector));
          return order > 0 || (order === 0 && r.file === hover.file && r.at > hover.at);
        });
        if (!wins) lost.push(`${where(on)} loses ${shared.join(', ')} to ${where(hover)}`);
      }
    }
    expect(lost).toEqual([]);
  });

  it('the rule itself: specificity as the browser counts it', () => {
    expect(specificity('.wavelyne-roll-button:hover')).toEqual([0, 2, 0]);
    expect(specificity('.wavelyne-strip-button:hover:not(:disabled)')).toEqual([0, 3, 0]);
    expect(specificity(".wavelyne-roll-button[aria-pressed='true']")).toEqual([0, 2, 0]);
    expect(specificity(".wavelyne-roll-button[aria-pressed='true']:hover:not(:disabled)")).toEqual(
      [0, 4, 0],
    );
    expect(
      specificity(".wavelyne-transport-button:not([data-role='record'])[aria-pressed='true']"),
    ).toEqual([0, 3, 0]);
    expect(specificity(':where(:root.on) a:any-link')).toEqual([0, 1, 1]);
  });
});

describe('a toggle that is off', () => {
  /** The rules that draw `name` with no state and no pointer: `.name` alone. */
  const restOf = (name: string): Rule[] => RULES.filter((r) => subject(r.selector) === `.${name}`);

  it('⛔ is gray at rest — never green, never white', () => {
    const wrong: string[] = [];
    for (const name of TOGGLES) {
      const rest = restOf(name);
      if (rest.length === 0) wrong.push(`.${name} has no rule of its own`);
      for (const r of rest) {
        const ink = r.decls.get('color');
        if (ink !== undefined && ink !== GRAY) wrong.push(`${where(r)}: color ${ink}`);
        for (const p of PAINT) {
          if (GREEN.test(r.decls.get(p) ?? '')) wrong.push(`${where(r)}: ${p} is green`);
        }
      }
    }
    expect(wrong).toEqual([]);
  });

  it('⛔ is white under the pointer — never green, which is what on looks like', () => {
    const wrong: string[] = [];
    for (const name of TOGGLES) {
      const on = onRules.find((r) => classes(subject(r.selector)).includes(name));
      if (on === undefined) continue;
      const hovers = hoversOf(on);
      const white = hovers.some((r) => PAINT.some((p) => r.decls.get(p) === WHITE));
      if (!white) wrong.push(`.${name} has no white under the pointer`);
      for (const r of hovers) {
        for (const p of PAINT) {
          if (GREEN.test(r.decls.get(p) ?? '')) wrong.push(`${where(r)}: ${p} is green`);
        }
      }
    }
    expect(wrong).toEqual([]);
  });
});

/**
 * ⛔ The hardware set's components draw their own lit state (the owner, 2026-10-06), so a
 * toggle they render needs no on rule of its own.
 */
const ART_COMPONENTS = new Set(['HardButton', 'HardToggle']);

describe('every toggle has an on look (TASK-678: the M12–M14 faces and everything after)', () => {
  it('⛔ a fold draws open as on: a rule of its own for `aria-expanded`', () => {
    // ⚠ The canary: the folds the scan must find, or every assertion passes over nothing.
    const found = FOLD_ELEMENTS.map((fold) => fold.classes.join(' '));
    for (const known of [
      'wavelyne-wt-disclosure',
      'wavelyne-kit-cap',
      'wavelyne-shadows-head',
      'wavelyne-keys-toggle',
      'wavelyne-drums-name wavelyne-pattern-fold',
    ]) {
      expect(found, known).toContain(known);
    }
    const drawn = new Set(
      onRules
        .filter((rule) => FOLD.test(subject(rule.selector)))
        .flatMap((rule) => classes(subject(rule.selector))),
    );
    const missing = FOLD_ELEMENTS.filter((fold) => !fold.classes.some((c) => drawn.has(c))).map(
      (fold) => `${fold.file}: ${fold.classes.join(' ')}`,
    );
    expect(missing).toEqual([]);
  });

  it('⛔ an element that wears aria-pressed under a class of its own has that class drawn on', () => {
    // ⚠ A toggle whose class no stylesheet draws `[aria-pressed='true']` for looks the same on
    // and off: the rules above cannot catch it, because there is no rule to read.
    // ⚠ On, as the rules above read it (`ON`), or picked: the state a toggle shows itself by —
    // on the element itself or on an ancestor (Wavelyne Storm's point lights with its bolt).
    const state = /\[(?:aria-pressed|aria-checked|data-on|data-picked)(?:='true')?\]/;
    const drawnOn = new Set(
      RULES.filter((rule) => state.test(rule.selector)).flatMap((rule) =>
        [...rule.selector.matchAll(/\.([\w-]+)/g)].map((m) => m[1] ?? ''),
      ),
    );
    const missing: string[] = [];
    for (const file of FILES.filter((name) => name.endsWith('.tsx') && !isTestFile(name))) {
      const source = readFileSync(file, 'utf8');
      for (const m of source.matchAll(/<(\w+)\b([^>]*?)aria-pressed=\{[^}]*\}([^>]*)>/gs)) {
        if (ART_COMPONENTS.has(m[1] ?? '')) continue;
        const attributes = (m[2] ?? '') + (m[3] ?? '');
        const found = /className=(?:"([^"]+)"|\{`([^`]+)`\}|\{'([^']+)'\})/.exec(attributes);
        const classes = (found?.[1] ?? found?.[2] ?? found?.[3] ?? '')
          .split(/\s+/)
          .filter((name) => name !== '' && !name.includes('${'));
        if (classes.length === 0 || classes.some((name) => ART.has(name))) continue;
        if (!classes.some((name) => drawnOn.has(name))) {
          missing.push(`${file.slice(SRC.length + 1)}: <${m[1]} className="${classes.join(' ')}">`);
        }
      }
    }
    expect(missing).toEqual([]);
  });
});
