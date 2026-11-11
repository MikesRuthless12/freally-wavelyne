/**
 * ⛔⛔ **EVERY STEP POINTS AT A CONTROL WAVELYNE REALLY DRAWS** — TASK-361G.
 *
 * ▶ A walkthrough is a list of `data-testid`s, and a `data-testid` is a string:
 * rename a control, or move it, and a step goes on naming a target nothing draws
 * — a ring round nothing, beside a sentence about a key that is not there. This
 * project's signature defect is a mechanism with nothing calling it; the
 * walkthrough's version is **a caller with nothing behind it**, and it looks
 * exactly like a working step until somebody follows it.
 *
 * Three gates, so nothing a step names is taken on trust:
 *
 * 1. **the source**: each target's id is drawn by the component named for it,
 *    as a literal or as the prefix of the template that draws one per row;
 * 2. **the render**: the real components, drawn in the states each step meets,
 *    and the walkthrough's own resolver finds the control a producer should
 *    press — the three rows, MIDI Master's *Add*, each plugin's *Open*;
 * 3. **never nothing**: every step's last target is a titlebar control, which
 *    is always drawn.
 *
 * And every sentence a step can say is in English and in all eighteen
 * catalogues.
 */

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard as DeviceCardData } from '../../bindings/DeviceCard';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { Home } from '../../bindings/Home';
import type { ScannedPlugin } from '../../bindings/ScannedPlugin';
import { LOCALE_CODES } from '../../i18n/locales';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { Browser } = await import('../explorer/Browser');
const { DeviceCardView } = await import('../devices/DeviceCard');
const { DropNotice } = await import('../arrangement/DropNotice');
const { MenuBar } = await import('../menus/MenuBar');
const { PanelButtons } = await import('../titlebar/PanelButtons');
const { resetMenusForTest } = await import('../menus/openMenu');
const { resetBrowserForTest, useBrowser } = await import('../../state/browser');
const { dismissLanded, useDropLanded } = await import('../../state/drop');
const { resetPreviewForTest } = await import('../../state/preview');
const { resetAddGuardForTest, usePlugins, useRack } = await import('../../state/plugins');
const { useMixer } = await import('../../state/seam');
const { TUTORIAL_PLUGINS, TUTORIAL_STEPS } = await import('../../state/tutorial');
const { findTarget } = await import('./target');

const ROOT = join(__dirname, '..', '..', '..');

const stepNamed = (id: string) => {
  const step = TUTORIAL_STEPS.find((each) => each.id === id);
  if (step === undefined) throw new Error(`no step ${id}`);
  return step;
};

/** ⚠ jsdom lays nothing out: every element gets a box, so it counts as shown. */
const shown = () => true;

/** The ids a target names. */
const idsOf = (testId: string | readonly string[]): readonly string[] =>
  typeof testId === 'string' ? [testId] : testId;

// ── 1. The source ────────────────────────────────────────────────────────────

/**
 * Every id a component draws: `data-testid="x"` and `testId="x"` as written,
 * and a template's text up to its first `${` as a prefix.
 */
function drawnIn(file: string): { readonly whole: Set<string>; readonly prefixes: Set<string> } {
  const source = readFileSync(join(ROOT, file), 'utf8');
  const whole = new Set<string>();
  const prefixes = new Set<string>();
  for (const match of source.matchAll(/(?:data-testid|testId)=(?:"([^"]+)"|\{`([^`]*)`\})/g)) {
    if (match[1] !== undefined) whole.add(match[1]);
    if (match[2] !== undefined) prefixes.add(match[2].split('${')[0] ?? '');
    // ⚠ THE LAYOUT PASS (TASK-437I): the kit's `Tabs`, `Segmented` and dropdowns
    // draw their parts as `${testId}-${value}` (the editor's `editor-tab-rack`),
    // so a kit component's `testId="x"` draws every `x-…` too.
    if (match[1] !== undefined && /\btestId=/.test(match[0])) prefixes.add(`${match[1]}-`);
  }
  // ⚠ A menu's button is `${id}-menu-button`, drawn by `Menu` for each
  // `<Menu id="…">` its caller writes.
  for (const match of source.matchAll(/<Menu id="([\w-]+)"/g)) {
    whole.add(`${match[1]}-menu-button`);
  }
  return { whole, prefixes };
}

describe('⛔ 1. every target is drawn by the component named for it', () => {
  const targets = TUTORIAL_STEPS.flatMap((step) =>
    step.targets.map((target) => ({ step: step.id, target })),
  );

  it('has targets to check at all', () => {
    expect(targets.length).toBeGreaterThan(TUTORIAL_STEPS.length * 2);
  });

  it.each(targets.map(({ step, target }) => [step, idsOf(target.testId).join(' | '), target]))(
    '%s → %s',
    (_step, _ids, target) => {
      expect(existsSync(join(ROOT, target.drawnBy)), `${target.drawnBy} does not exist`).toBe(true);
      const { whole, prefixes } = drawnIn(target.drawnBy);
      for (const id of idsOf(target.testId)) {
        const drawn =
          target.prefix === true
            ? prefixes.has(id)
            : whole.has(id) ||
              [...prefixes].some((prefix) => prefix !== '' && id.startsWith(prefix));
        expect(drawn, `${target.drawnBy} draws no "${id}"`).toBe(true);
      }
    },
  );
});

// ── 3. Never nothing ─────────────────────────────────────────────────────────

/**
 * ⛔ **The two steps whose subject IS the arrangement end on its canvas** —
 * TASK-398B. ▶ They ended on the titlebar's *Arrangement* button while the rack
 * could take the centre's place (2026-09-16); the rack docks above the timeline
 * now, the button is retired, and the timeline has no hide — so its canvas is
 * in the main window whenever a ring there could reach it. ⚠ The one exception
 * is a timeline the producer moved to its own window, and no ring in this window
 * reaches that: the retired button never raised a detached timeline either.
 */
const ENDS_ON_THE_ARRANGEMENT = new Set(['dragSong', 'dropNotice']);

describe('⛔ 3. every step ends on a control that is always drawn', () => {
  it.each(TUTORIAL_STEPS.map((step) => [step.id, step]))('%s', (id, step) => {
    const last = step.targets[step.targets.length - 1];
    expect(last, 'a step with no targets').toBeDefined();
    if (last === undefined) return;
    expect(idsOf(last.testId)).toHaveLength(1);
    expect(last.state ?? last.whileShown ?? last.onCard ?? last.prefix).toBeUndefined();
    if (ENDS_ON_THE_ARRANGEMENT.has(id)) {
      expect(idsOf(last.testId)[0]).toBe('arrangement-canvas');
      expect(last.drawnBy).toBe('src/components/arrangement/Timeline.tsx');
      return;
    }
    // ⚠ The titlebar's panel buttons: drawn in the main window always.
    expect(idsOf(last.testId)[0]).toMatch(/^panel-button-(explorer|editor)$/);
    expect(last.drawnBy).toBe('src/components/titlebar/PanelButtons.tsx');
  });

  it('⛔ names no titlebar button the row no longer draws', () => {
    // ▶ `panel-button-` is a template prefix in `PanelButtons.tsx`, so gate 1
    // passes any id under it: this asks the PANELS table itself.
    render(<PanelButtons />);
    for (const step of TUTORIAL_STEPS) {
      for (const target of step.targets) {
        for (const each of idsOf(target.testId)) {
          if (!each.startsWith('panel-button-')) continue;
          expect(screen.queryByTestId(each), `${step.id} names ${each}`).not.toBeNull();
        }
      }
    }
  });
});

// ── The words ────────────────────────────────────────────────────────────────

describe('⛔ every sentence a step can say is in all eighteen catalogues', () => {
  const keys = [
    ...new Set(
      TUTORIAL_STEPS.flatMap((step) => [
        step.title,
        step.about,
        ...step.targets.map((target) => target.say),
      ]),
    ),
  ];

  /** A dotted key out of one catalogue. */
  const read = (catalog: unknown, key: string): unknown =>
    key
      .split('.')
      .reduce<unknown>(
        (node, part) =>
          typeof node === 'object' && node !== null
            ? (node as Record<string, unknown>)[part]
            : undefined,
        catalog,
      );

  it.each(LOCALE_CODES.map((code) => [code]))('%s', (code) => {
    const catalog: unknown = JSON.parse(
      readFileSync(join(ROOT, 'src', 'i18n', 'locales', `${code}.json`), 'utf8'),
    );
    for (const key of keys) {
      expect(typeof read(catalog, key), `${code} · ${key}`).toBe('string');
    }
  });
});

// ── 2. The render ────────────────────────────────────────────────────────────

const HOME: Home = {
  places: [{ place: 'plugins', labelKey: 'places.plugins', count: 3, needsNotes: false }],
  roots: [],
  kits: [],
};

function scanned(uid: string, name: string): ScannedPlugin {
  return {
    descriptor: {
      identity: { uid, name, vendor: 'Freally', version: '1.0.0' },
      format: 'clap',
      path: `C:\\Program Files\\Common Files\\CLAP\\${name}.clap`,
      domain: 'audio',
      hasEditor: true,
      whatItIs: '',
    },
    key: { path: '', modified: 0, size: 0 },
  };
}

function row(uid: string, name: string): DeviceRow {
  return {
    typeId: uid,
    name,
    whatItIs: '',
    canHear: true,
    needsSample: false,
    domain: 'audio',
    pitchMod: false,
    family: '',
    roles: [],
  };
}

const THREE = Object.values(TUTORIAL_PLUGINS).map(({ uid, name }) => ({
  uid,
  name: `Freally ${name}`,
}));

/** The browser, in the Plugins place, listing the three. */
function inPlugins(selected: string | null): void {
  usePlugins.setState({
    loaded: true,
    state: {
      folders: [],
      foldersRemaining: 5,
      scanning: null,
      index: { plugins: THREE.map(({ uid, name }) => scanned(uid, name)), blocked: [] },
    },
  });
  useBrowser.setState({
    home: HOME,
    devices: THREE.map(({ uid, name }) => row(uid, name)),
    history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'plugins' }], cursor: 1 },
  });
  useMixer.setState({ selected });
  useRack.setState({
    view: {
      track: selected ?? '',
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
}

function hostedCard(id: string, name: string, hasEditor: boolean): DeviceCardData {
  return {
    id,
    name,
    vendor: 'Freally',
    badge: 'CLAP',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor,
    face: { visual: 'none', width: 'normal', headline: 0 },
    group: null,
    knobs: [],
  };
}

function cards(hasEditor: boolean) {
  const noop = () => undefined;
  return (
    <>
      {THREE.map(({ name }, index) => (
        <DeviceCardView
          key={name}
          card={hostedCard(`card-${index}`, name, hasEditor)}
          index={index}
          onBypass={noop}
          onRemove={noop}
          onOpenEditor={noop}
          onReload={noop}
          onLocate={noop}
          onParam={noop}
          reorder={{ group: 'device-card' }}
          dragging={false}
        />
      ))}
    </>
  );
}

/** What the resolver rings for a step, by `data-testid`. */
const ringed = (id: string): readonly (string | null)[] =>
  findTarget(stepNamed(id), document, shown)?.elements.map((element) =>
    element.getAttribute('data-testid'),
  ) ?? [];

describe('⛔⛔ 2. the real components, and what each step rings among them', () => {
  beforeEach(() => {
    resetBrowserForTest();
    resetPreviewForTest();
    resetAddGuardForTest();
    resetMenusForTest();
    dismissLanded();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('step 1, at the categories: the Plugins place', () => {
    useBrowser.setState({ home: HOME, history: { entries: [{ kind: 'categories' }], cursor: 0 } });
    render(<Browser />);
    expect(ringed('find')).toEqual(['browser-place-plugins']);
  });

  it('⛔ step 1, in Plugins: the three bundled rows, ringed together', () => {
    inPlugins('track-1');
    render(<Browser />);
    expect(ringed('find')).toEqual(THREE.map(({ uid }) => `plugin-${uid}`));
  });

  it('step 1, inside a folder: the browser’s ‹, back to the categories', () => {
    useBrowser.setState({
      home: HOME,
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'drumPacks' }],
        cursor: 1,
      },
    });
    render(<Browser />);
    expect(ringed('find')).toEqual(['explorer-back']);
  });

  it('step 1, with the explorer hidden: its titlebar button', () => {
    render(<PanelButtons />);
    expect(ringed('find')).toEqual(['panel-button-explorer']);
  });

  it('⛔ step 2, with a track selected: MIDI Master’s own Add', () => {
    inPlugins('track-1');
    render(<Browser />);
    expect(ringed('addMidiMaster')).toEqual([`plugin-add-${TUTORIAL_PLUGINS.midiMaster.uid}`]);
  });

  it('step 2, with no track selected: the track names, to select one', () => {
    inPlugins(null);
    render(
      <>
        <Browser />
        {/* ⚠ The arrangement's header column, by its id — gate 1 holds that
            `Arrangement.tsx` draws it; drawing the whole arrangement here
            would test the arrangement. */}
        <div data-testid="arrangement-headers" />
      </>,
    );
    expect(ringed('addMidiMaster')).toEqual(['arrangement-headers']);
  });

  it('step 2, from the Track menu: MIDI, then the menu that makes one', () => {
    useBrowser.setState({
      home: HOME,
      devices: [],
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'plugins' }],
        cursor: 1,
      },
    });
    usePlugins.setState({
      loaded: true,
      state: {
        folders: [],
        foldersRemaining: 5,
        scanning: null,
        index: { plugins: [], blocked: [] },
      },
    });
    render(
      <>
        <MenuBar />
        <Browser />
      </>,
    );
    // In Plugins, with MIDI Master not listed for this lane: the Track menu.
    expect(ringed('addMidiMaster')).toEqual(['track-menu-button']);
    fireEvent.click(screen.getByTestId('track-menu-button'));
    expect(ringed('addMidiMaster')).toEqual(['menu-track-add-midi']);
    expect(ringed('flipcopy')).toEqual(['menu-track-add-audio']);
  });

  it('⛔ steps 2, 3, 6 and 7 on the rack: each plugin’s own card and its Open', () => {
    render(cards(true));
    expect(ringed('addMidiMaster')).toEqual(['device-card-card-0']);
    expect(ringed('openMidiMaster')).toEqual(['device-open-card-0']);
    expect(ringed('flipcopy')).toEqual(['device-open-card-1']);
    expect(ringed('takelight')).toEqual(['device-open-card-2']);
  });

  it('⚠ on a system that cannot show a plugin’s window: the card, which says so', () => {
    render(cards(false));
    expect(ringed('openMidiMaster')).toEqual(['device-card-card-0']);
    expect(findTarget(stepNamed('openMidiMaster'), document, shown)?.target.say).toBe(
      'tutorial.say.noWindow',
    );
  });

  it('step 5: the drop notice, once a song has landed', () => {
    act(() => {
      useDropLanded.setState({
        landed: { tracks: 4, sections: 6, defaultSound: [], signatureSound: [] },
      });
    });
    render(
      <>
        <DropNotice />
        <PanelButtons />
      </>,
    );
    expect(ringed('dropNotice')).toEqual(['drop-landed']);
  });

  it('steps 4 and 5 ring the arrangement itself, which the rack no longer takes the place of', () => {
    // ⚠ TASK-398B: the canvas stands in for the timeline here — it is the id
    // `Timeline` draws, and jsdom does not run the arrangement's canvas.
    render(
      <>
        <PanelButtons />
        <div data-testid="arrangement-canvas" />
      </>,
    );
    expect(ringed('dragSong')).toEqual(['arrangement-canvas']);
    expect(ringed('dropNotice')).toEqual(['arrangement-canvas']);
    expect(ringed('openMidiMaster')).toEqual(['panel-button-editor']);
  });

  it('⚠ a control that is not on screen is passed over', () => {
    render(<PanelButtons />);
    expect(findTarget(stepNamed('find'), document, () => false)).toBeNull();
  });
});
