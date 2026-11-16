/**
 * ⛔⛔ **THE LOOK SAMPLES: WAVELYNE REVERB'S FACE, WAVELYNE DELAY'S FACE, THE CARD** — TASK-679C.
 *
 * Each face draws its picture from the engine's answer (`look.fixture.json`, written by
 * `wavelyne_app::lookview`'s test from the device itself) and nothing without it; places every
 * control the device has exactly once, the main ones large and named with their values, the rest
 * in titled sections; turns a control through the one door (`onParam`); its toggles are the
 * kit's (the four looks); no inline cursor; its colours the themes' tokens. The card is the face
 * in small: the family's edge, the preset menu, the picture, the main knobs named.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { DeviceCard } from '../../../bindings/DeviceCard';
import type { DevicePanelView } from '../../../bindings/DevicePanelView';
import type { NoteView } from '../../../bindings/NoteView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { TimeView } from '../../../bindings/TimeView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { PLUGIN_DRAG_GROUP } from '../../../lib/pointerDrag';
import { resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import { landParamChanged, resetPluginsForTest, useRack } from '../../../state/plugins';
import { stripComments } from '../../../styles/tokens.parse';
import { DeviceCardView } from '../DeviceCard';
import { valueFromTravel } from '../taper';

import { FAMILIES, familyOf } from './families';
import {
  bandArea,
  binsWithin,
  delayAxis,
  linearAxis,
  levelTop,
  reverbAxis,
  stems,
  timeText,
  RANGE_DB,
} from './geometry';
import fixture from './look.fixture.json';
import { DELAY, LOOKS, REVERB, placedIds, sectionIds, unitIds } from './layouts';
import { DELAY_READINGS, filterPresets, forgetLibraries, groupPresets } from './parts';
import { forgetPresetRefusals } from './presetMark';
import { NotePicture } from './NotePicture';
import { LOOK_FACES } from './registry';
import { DelayPicture, ReverbPicture } from './Pictures';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

type Device = 'reverb' | 'delay';
const DEVICES: readonly Device[] = ['reverb', 'delay'];

const TRACK = 'track-1';
const DEVICE = 'dev-1';

/** The engine's own picture of each device at its defaults. */
function viewOf(device: Device): TimeView {
  return fixture[device].view;
}

/** A device's controls as the panel holds them, each at its default unless `over` says. */
function controls(device: Device, over: Record<string, number> = {}): PanelParam[] {
  return (fixture[device].params as PanelParam[]).map((spec) => ({
    ...spec,
    value: over[spec.id] ?? spec.default,
  }));
}

function indexOf(device: Device, id: string): number {
  return fixture[device].params.findIndex((spec) => spec.id === id);
}

/** ⚠ What the engine answers each command with, per test. */
let answers: Record<string, unknown>;

beforeEach(() => {
  answers = {};
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
  forgetLibraries();
  forgetPresetRefusals();
  // ⚠ The preset mark is the project's record, read from the rack's store: each test starts
  // with no rack and no open panel.
  resetPluginsForTest();
  useRack.setState({ panel: undefined, panelFor: undefined });
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}

/**
 * `device`'s open panel as the backend answers it, wearing `preset` or nothing — what a control's
 * move, a preset put on and a project opened all carry (`DevicePanelView.preset`).
 */
function panelOf(device: Device, preset?: { name: string; edited: boolean }): DevicePanelView {
  return {
    id: DEVICE,
    typeId: device,
    name: device === 'reverb' ? 'Wavelyne Reverb' : 'Wavelyne Delay',
    whatItIs: 'a look device',
    latencySamples: 0,
    latencyMs: 0,
    params: controls(device),
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
    ...(preset === undefined ? {} : { preset }),
  };
}

/** What a write to `device` answers: the seam, and its panel wearing `preset`. */
function changed(device: Device, preset?: { name: string; edited: boolean }): ParamChanged {
  return { seam: {} as ParamChanged['seam'], panel: panelOf(device, preset) };
}

function face(device: Device, params = controls(device), onParam = vi.fn()) {
  const Face = LOOK_FACES[device];
  if (Face === undefined) throw new Error(`no look face for ${device}`);
  return render(<Face track={TRACK} device={DEVICE} params={params} onParam={onParam} />);
}

/** Every `param-…` control now on screen, by its control id. */
function seen(into: Set<string>): void {
  for (const element of document.querySelectorAll('[data-testid^="param-"]')) {
    const id = element.getAttribute('data-testid') ?? '';
    if (/-list$/.test(id) || /-now$/.test(id)) continue;
    // ⚠ A segmented switch's choices wear `param-<id>-<n>`, a time's switch `param-<id>-sync`.
    const control = element.closest('[data-control]')?.getAttribute('data-control');
    into.add(control ?? id.slice('param-'.length));
  }
}

/** Every tab, every kind and every unit of `device`'s detail, `then` after each. */
function walkEverything(device: Device, then: () => void): void {
  then();
  const tabs = () => within(screen.getByTestId(`${device}-sections`)).getAllByRole('tab');
  for (let at = 0; at < tabs().length; at += 1) {
    fireEvent.click(tabs()[at] as HTMLElement);
    then();
    const section = screen.getByTestId(`${device}-sections`).getAttribute('data-testid') ?? '';
    void section;
    const kinds = document.querySelector(`[data-testid$="-kind"]`);
    const kindCount =
      kinds === null ? 1 : within(kinds as HTMLElement).getAllByRole('radio').length;
    for (let kind = 0; kind < kindCount; kind += 1) {
      const kindCaps = document.querySelector(`[data-testid$="-kind"]`);
      if (kindCaps !== null) {
        fireEvent.click(within(kindCaps as HTMLElement).getAllByRole('radio')[kind] as HTMLElement);
        then();
      }
      const unit = document.querySelector(`[data-testid$="-unit"]`);
      if (unit === null) continue;
      if (unit.getAttribute('role') === 'radiogroup') {
        for (const cap of within(unit as HTMLElement).getAllByRole('radio')) {
          fireEvent.click(cap);
          then();
        }
      } else {
        // A long run: its dropdown, each unit chosen in turn.
        const count = Number(
          unit.closest('.wavelyne-look-units')?.getAttribute('data-count') ?? 0,
        );
        for (let pick = 1; pick <= count; pick += 1) {
          fireEvent.click(unit);
          const option = document.querySelector(
            `[data-testid="${unit.getAttribute('data-testid') ?? ''}-list"] [data-value="${String(pick)}"]`,
          );
          if (option !== null) fireEvent.click(option);
          then();
        }
      }
    }
  }
}

describe('⛔ the layouts place every control exactly once', () => {
  it.each(DEVICES)('%s: its layout is its list', (device) => {
    const placed = placedIds(LOOKS[device] ?? REVERB);
    const ids = fixture[device].params.map((spec) => spec.id);
    expect(new Set(placed).size, 'placed twice').toBe(placed.length);
    expect([...placed].sort()).toEqual([...ids].sort());
  });

  it('the main row is four to six controls, the head names what the device is', () => {
    for (const look of [REVERB, DELAY]) {
      expect(look.main.length).toBeGreaterThanOrEqual(4);
      expect(look.main.length).toBeLessThanOrEqual(6);
      expect(look.head.length).toBeGreaterThan(0);
    }
  });

  it('⛔ the card carries the face’s main controls (the backend’s CARD_CONTROLS)', () => {
    // ⚠ `wavelyne_app::plugins::CARD_CONTROLS` names these; `a_look_device_carries_its_faces_main_controls`
    // holds them to the device. The card's cells are the face's main cells of those ids.
    expect(
      ['size', 'decay', 'predelay', 'mix'].every((id) => REVERB.main.some((c) => c.id === id)),
    ).toBe(true);
    expect(
      ['time', 'feedback', 'high_cut', 'mix'].every((id) => DELAY.main.some((c) => c.id === id)),
    ).toBe(true);
    expect(DELAY.main.find((cell) => cell.id === 'time')?.sync).toBe('sync');
  });

  it('a run of units names each unit’s controls', () => {
    const eq = REVERB.sections.find((section) => section.key === 'eq');
    const band = eq?.pages?.[0];
    expect(band).toBeDefined();
    if (band !== undefined) expect(unitIds(band, 3)).toContain('decay_eq3_time');
    expect(sectionIds(eq ?? REVERB.sections[0]!)).toContain('band6_placement');
  });
});

describe.each(DEVICES)('⛔ %s’s face', (device) => {
  it('draws its head, its picture, its main row and its sections', async () => {
    answers = { time_view: viewOf(device) };
    face(device);
    await settle();
    expect(screen.getByTestId(`face-${device}`)).toBeInTheDocument();
    expect(screen.getByTestId(`${device}-head`)).toBeInTheDocument();
    expect(screen.getByTestId(`${device}-picture`)).toBeInTheDocument();
    expect(screen.getByTestId(`${device}-sections`)).toBeInTheDocument();
    const main = screen.getByTestId(`${device}-main`);
    expect(within(main).getAllByRole('slider').length).toBeGreaterThanOrEqual(4);
  });

  it('⛔ names every main knob and shows its value', () => {
    face(device);
    const main = screen.getByTestId(`${device}-main`);
    for (const cell of main.querySelectorAll('.wavelyne-look-cell')) {
      const name = cell.querySelector('.wavelyne-look-name');
      expect(name?.textContent?.trim().length, 'a cell with no name').toBeGreaterThan(0);
      const value = cell.querySelector('.wavelyne-knob-readout, .wavelyne-look-value');
      expect(value?.textContent?.trim().length, 'a cell with no value').toBeGreaterThan(0);
    }
  });

  it('⛔ reaches every control the device has, by tab, kind and unit', () => {
    face(device);
    const reached = new Set<string>();
    walkEverything(device, () => {
      seen(reached);
    });
    const ids = fixture[device].params.map((spec) => spec.id);
    // ⚠ A time's Sync is drawn while it is synced; its switch (`param-time-sync`) is the way to it.
    const missing = ids.filter((id) => !reached.has(id) && !(device === 'delay' && id === 'sync'));
    expect(missing, 'controls no tab, kind or unit shows').toEqual([]);
  });

  it('⛔ a main knob turned reaches the device through the one door', () => {
    const onParam = vi.fn();
    const first = (device === 'reverb' ? REVERB : DELAY).main[device === 'delay' ? 1 : 0];
    face(device, controls(device), onParam);
    const knob = screen.getByTestId(`param-${first?.id ?? ''}`);
    fireEvent.keyDown(knob, { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalled();
    const [index, value] = onParam.mock.calls.at(-1) as [number, number];
    expect(index).toBe(indexOf(device, first?.id ?? ''));
    const param = controls(device)[index] as PanelParam;
    expect(value).toBeCloseTo(valueFromTravel(param, param.travel + 0.01), 6);
  });

  it('⛔ its switch is the kit’s icon toggle — the four looks', () => {
    face(device);
    const freeze = screen.getByTestId('param-freeze');
    expect(freeze).toHaveAttribute('aria-pressed', 'false');
    expect(freeze.className).toContain('wavelyne-kit-cap');
  });

  it('⛔ no control carries an inline cursor', () => {
    face(device);
    walkEverything(device, () => {
      for (const element of document.querySelectorAll<HTMLElement>('[style]')) {
        expect(element.style.cursor, element.outerHTML.slice(0, 80)).toBe('');
      }
    });
  });

  it('⛔ draws nothing of the picture before the engine answers', async () => {
    face(device);
    await settle();
    const picture = screen.getByTestId(`${device}-picture`);
    expect(picture.querySelectorAll('path, rect, circle').length).toBe(0);
  });
});

describe('⛔ Wavelyne Reverb’s picture is its walls and its tail, from the engine', () => {
  /** The reverb in a mode with early reflections, as the engine draws it. */
  const withWalls: TimeView = {
    ...viewOf('reverb'),
    early: [
      { atS: 0.024, db: -6, side: 0 },
      { atS: 0.031, db: -8, side: 1 },
      { atS: 0.052, db: -12, side: 0 },
    ],
  };

  it('draws the tail’s three bands and the RT60 the engine reads', () => {
    render(
      <ReverbPicture
        view={viewOf('reverb')}
        rt60={1.2}
        outPeak={0.2}
        frozen={false}
        size="face"
        testId="r"
      />,
    );
    const tail = screen.getByTestId('r-tail');
    expect(tail.querySelectorAll('.wavelyne-look-band-fill').length).toBeGreaterThanOrEqual(2);
    expect(tail.querySelectorAll('.wavelyne-look-band-line').length).toBeGreaterThanOrEqual(2);
    expect(screen.getByTestId('r-rt60')).toBeInTheDocument();
    expect(screen.getByTestId('look-ruler')).toBeInTheDocument();
  });

  it('draws each wall where the reverb put it, the left filled and the right hollow', () => {
    render(
      <ReverbPicture
        view={withWalls}
        rt60={null}
        outPeak={null}
        frozen={false}
        size="face"
        testId="r"
      />,
    );
    const walls = screen.getByTestId('r-walls');
    const heads = walls.querySelectorAll('circle');
    expect(heads).toHaveLength(3);
    expect(heads[1]).toHaveAttribute('data-side', '1');
    // ⛔ The walls get the first part of the screen; a later wall stands right of an earlier one.
    const xs = [...heads].map((head) => Number(head.getAttribute('cx')));
    expect(xs[0]).toBeLessThan(xs[2] ?? 0);
  });

  it('draws nothing, and says it waits, with no view', () => {
    render(
      <ReverbPicture view={null} rt60={2} outPeak={0.5} frozen={false} size="face" testId="r" />,
    );
    expect(screen.queryByTestId('r-tail')).toBeNull();
    expect(screen.queryByTestId('r-rt60')).toBeNull();
  });

  it('says it is frozen, over the space it holds', () => {
    render(
      <ReverbPicture
        view={viewOf('reverb')}
        rt60={null}
        outPeak={null}
        frozen
        size="face"
        testId="r"
      />,
    );
    expect(screen.getByTestId('r-frozen')).toBeInTheDocument();
    expect(screen.getByTestId('r')).toHaveAttribute('data-frozen', 'true');
  });
});

describe('⛔ Wavelyne Delay’s picture is its echoes, from the engine', () => {
  it('draws every echo the engine found, the left up and the right down, in its bands', () => {
    const view = viewOf('delay');
    render(
      <DelayPicture
        view={view}
        lines={[0.5, 0.5]}
        outPeak={0.1}
        frozen={false}
        size="face"
        testId="d"
      />,
    );
    const echoes = screen.getByTestId('d-echoes').querySelectorAll('.wavelyne-look-echo');
    expect(echoes).toHaveLength(view.echoes.length);
    expect(view.echoes.length).toBeGreaterThan(2);
    const parts = screen.getByTestId('d-echoes').querySelectorAll('.wavelyne-look-echo-part');
    expect(new Set([...parts].map((part) => part.getAttribute('data-band')))).toEqual(
      new Set(['low', 'mid', 'high']),
    );
  });

  it('marks where each line reads now, from the engine’s readings', () => {
    render(
      <DelayPicture
        view={viewOf('delay')}
        lines={[0.25, 0.375]}
        outPeak={null}
        frozen={false}
        size="face"
        testId="d"
      />,
    );
    expect(screen.getByTestId('d-line1')).toBeInTheDocument();
    expect(screen.getByTestId('d-line2')).toBeInTheDocument();
  });

  it('draws nothing with no view', () => {
    render(
      <DelayPicture
        view={null}
        lines={[0.25, null]}
        outPeak={0.5}
        frozen={false}
        size="face"
        testId="d"
      />,
    );
    expect(screen.queryByTestId('d-echoes')).toBeNull();
    expect(screen.queryByTestId('d-line1')).toBeNull();
  });

  it('reads its readings from the places the engine writes them', () => {
    expect(DELAY_READINGS).toEqual(fixture.delayReadings);
  });
});

describe('⛔ the geometry', () => {
  it('a reverb with walls magnifies them; one without draws one window', () => {
    const plain = reverbAxis(viewOf('reverb'), 700);
    expect(plain.split).toBeNull();
    const walled = reverbAxis(
      { ...viewOf('reverb'), early: [{ atS: 0.04, db: -6, side: 0 }] },
      700,
    );
    expect(walled.split).toBeCloseTo(210, 6);
    expect(walled.x(walled.earlyS)).toBeCloseTo(210, 6);
    expect(walled.x(viewOf('reverb').spanS)).toBeCloseTo(700, 6);
  });

  it('⛔ no two labelled ticks stand closer than their words need', () => {
    for (const axis of [
      reverbAxis(viewOf('reverb'), 764),
      reverbAxis({ ...viewOf('reverb'), early: [{ atS: 0.06, db: -6, side: 0 }] }, 764),
      delayAxis(viewOf('delay'), 764),
      delayAxis(viewOf('delay'), 236),
    ]) {
      const xs = axis.ticks.filter((tick) => tick.labelled).map((tick) => tick.x);
      for (let at = 1; at < xs.length; at += 1) {
        expect((xs[at] ?? 0) - (xs[at - 1] ?? 0)).toBeGreaterThanOrEqual(44);
      }
    }
  });

  it('a band below the picture’s foot draws nothing', () => {
    const x = (s: number) => s * 100;
    expect(bandArea([-200, -200], 0, 1, x, 0, 100)).toBe('');
    expect(bandArea([-6, -12], 0, 1, x, 0, 100)).not.toBe('');
  });

  it('bins within a window are the window’s', () => {
    const window = binsWithin([1, 2, 3, 4], 0, 4, 1, 3);
    expect(window.values).toEqual([2, 3]);
    expect(window.from).toBe(1);
    expect(window.to).toBe(3);
  });

  it('an echo’s stem is split by its bands’ energy, its reach by its level', () => {
    const view = viewOf('delay');
    const drawn = stems(view, (s) => s, 70);
    const top = levelTop(view);
    for (const stem of drawn) {
      const total = stem.parts.low + stem.parts.mid + stem.parts.high;
      expect(total).toBeCloseTo(stem.reach, 6);
      expect(stem.reach).toBeLessThanOrEqual(70);
      expect(stem.reach).toBeGreaterThanOrEqual(0);
      // ⚠ An echo under the picture's foot reaches nowhere, so it is not drawn.
      if (stem.echo.db <= top - RANGE_DB) expect(stem.reach).toBeCloseTo(0, 6);
    }
  });

  it('a ruler says its seconds plainly', () => {
    expect(timeText(0)).toBe('0');
    expect(timeText(0.05)).toBe('50 ms');
    expect(timeText(1.5)).toBe('1.5 s');
    expect(timeText(2)).toBe('2 s');
  });
});

describe('⛔ the families', () => {
  it('names the samples’ families and falls back by domain', () => {
    expect(familyOf('reverb')).toBe('space');
    expect(familyOf('delay')).toBe('time');
    expect(familyOf('no_such', 'instrument')).toBe('instrument');
    expect(familyOf('no_such', 'note')).toBe('note');
    expect(familyOf('no_such', 'audio')).toBe('utility');
    expect(familyOf(undefined)).toBeUndefined();
  });

  it('each family has its accent, in both themes', () => {
    const tokens = readFileSync(join(__dirname, '../../../styles/tokens.css'), 'utf8');
    for (const family of FAMILIES) {
      expect(tokens).toContain(`--family-${family}:`);
      expect(tokens).toContain(`--light-family-${family}:`);
    }
  });
});

describe('⛔ the look’s stylesheet', () => {
  const css = stripComments(readFileSync(join(__dirname, 'look.css'), 'utf8'));

  it('uses tokens only: no colour written out', () => {
    expect(css.match(/#[0-9a-fA-F]{3,8}\b/g) ?? []).toEqual([]);
    expect(css.match(/\brgba?\(/g) ?? []).toEqual([]);
    expect(css.match(/\bhsla?\(/g) ?? []).toEqual([]);
  });

  it('⛔ never sets a cursor (the fleet’s comes from its own sheet)', () => {
    expect(css).not.toMatch(/cursor\s*:/);
  });

  it('⛔ leaves the toggles’ four looks to the kit', () => {
    expect(css).not.toMatch(/aria-pressed/);
    expect(css).not.toMatch(/wavelyne-kit-cap/);
  });

  it('⛔ gives every card one height', () => {
    expect(css).toMatch(/\.wavelyne-device-card\s*\{[^}]*block-size:\s*var\(--device-card-h\)/);
  });

  it('⛔ stands a card’s name and its preset’s line a step apart, in a head of one height', () => {
    // The release window's overlap check (2026-11-15): flush, the two lines' glyphs crossed.
    expect(css).toMatch(/\.wavelyne-device-titles\s*\{[^}]*gap:\s*var\(--space-1\)/);
    // ⚠ One number for the head and for the rack's group tick beside it (`--device-card-head`,
    // 42 px: `styles/devicepick.test.ts`).
    expect(css).toMatch(
      /\.wavelyne-device-card-head\s*\{[^}]*min-block-size:\s*var\(--device-card-head\)/,
    );
  });
});

/** A look card's knobs as the backend carries them (`CARD_CONTROLS`), at their defaults. */
function cardFor(device: Device, over: Partial<DeviceCard> = {}): DeviceCard {
  const ids =
    device === 'reverb'
      ? ['size', 'decay', 'predelay', 'mix']
      : ['time', 'sync', 'feedback', 'high_cut', 'mix'];
  const params = controls(device);
  return {
    id: '33333333-3333-4333-8333-333333333333',
    name: device === 'reverb' ? 'Wavelyne Reverb' : 'Wavelyne Delay',
    vendor: '',
    badge: 'STOCK',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    group: null,
    face: { visual: 'scope', width: 'normal', headline: 4 },
    knobs: ids.map((id) => ({
      at: indexOf(device, id),
      param: params[indexOf(device, id)] as PanelParam,
    })),
    typeId: device,
    ...over,
  };
}

function showCard(card: DeviceCard, onParam = vi.fn(), track: string | null = TRACK) {
  render(
    <DeviceCardView
      card={card}
      index={0}
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={vi.fn()}
      onRemove={vi.fn()}
      onOpenEditor={vi.fn()}
      onReload={vi.fn()}
      onLocate={vi.fn()}
      onParam={onParam}
      {...(track === null ? {} : { track })}
    />,
  );
  return onParam;
}

/** ⛔ The card with id `id` drawn from the rack's store, as `DeviceRack` draws it. */
function RackCard({ id }: { readonly id: string }) {
  const card = useRack((state) => state.view.cards.find((each) => each.id === id));
  if (card === undefined) return null;
  return (
    <DeviceCardView
      card={card}
      index={0}
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={vi.fn()}
      onRemove={vi.fn()}
      onOpenEditor={vi.fn()}
      onReload={vi.fn()}
      onLocate={vi.fn()}
      onParam={vi.fn()}
      track={TRACK}
    />
  );
}

describe.each(DEVICES)('⛔ %s’s card, the face in small', (device) => {
  it('wears its family, its preset menu, its picture and its main knobs, named', async () => {
    answers = {
      time_view: viewOf(device),
      factory_presets: [{ index: 0, name: 'First Light', tags: ['hall', 'vocal'] }],
    };
    const card = cardFor(device);
    showCard(card);
    await settle();
    const article = screen.getByTestId(`device-card-${card.id}`);
    expect(article).toHaveAttribute('data-family', device === 'reverb' ? 'space' : 'time');
    expect(screen.getByTestId(`device-presets-${card.id}`)).toBeInTheDocument();
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture.querySelectorAll('path, rect').length).toBeGreaterThan(0);
    const knobs = screen.getByTestId(`device-knobs-${card.id}`);
    const cells = knobs.querySelectorAll('.wavelyne-look-cell');
    expect(cells).toHaveLength(4);
    for (const cell of cells) {
      expect(cell.querySelector('.wavelyne-look-name')?.textContent?.trim()).not.toBe('');
    }
  });

  it('⛔ a card knob turned reaches the device at its own index', () => {
    const card = cardFor(device);
    const onParam = showCard(card);
    fireEvent.keyDown(screen.getByTestId(`device-knob-${card.id}-mix`), { key: 'ArrowDown' });
    expect(onParam).toHaveBeenCalledWith(card.id, indexOf(device, 'mix'), expect.any(Number));
  });

  it('draws no picture before the engine answers, and none with no track', async () => {
    const card = cardFor(device);
    showCard(card, vi.fn(), null);
    await settle();
    expect(screen.queryByTestId(`device-picture-${card.id}`)).toBeNull();
  });
});

describe('⛔ every other card takes the same form', () => {
  it('names each knob and shows its value; a hosted plugin wears no family', () => {
    const card = cardFor('reverb', {
      typeId: 'utility',
      name: 'Wavelyne Utility',
      knobs: [{ at: 0, param: controls('reverb')[0] as PanelParam }],
    });
    showCard(card);
    const article = screen.getByTestId(`device-card-${card.id}`);
    expect(article).toHaveAttribute('data-family', 'utility');
    expect(article.querySelector('.wavelyne-look-name')?.textContent).not.toBe('');
    expect(screen.queryByTestId(`device-picture-${card.id}`)).toBeNull();
  });

  it('a hosted plugin’s card has no family, no preset menu and no picture', () => {
    const { typeId: _typeId, ...hosted } = cardFor('reverb', {
      badge: 'VST3',
      vendor: 'Someone',
      knobs: [],
    });
    const card: DeviceCard = hosted;
    showCard(card);
    const article = screen.getByTestId(`device-card-${card.id}`);
    expect(article).not.toHaveAttribute('data-family');
    expect(screen.queryByTestId(`device-presets-${card.id}`)).toBeNull();
  });
});

/** A small factory library, by category. */
const LIBRARY = [
  { index: 0, name: 'Velvet Hall', tags: ['hall', 'vocal', 'warm'] },
  { index: 1, name: 'Tight Booth', tags: ['room', 'drums'] },
  { index: 2, name: 'Glass Cathedral', tags: ['hall', 'ambient', 'bright'] },
];

describe('⛔ the preset menu, on the face and on the card', () => {
  it('groups a library by its first tag and finds by name or any tag', () => {
    const groups = groupPresets(LIBRARY, 'other');
    expect(groups.map((group) => group.tag)).toEqual(['hall', 'room']);
    expect(groups[0]?.entries.map((entry) => entry.name)).toEqual([
      'Velvet Hall',
      'Glass Cathedral',
    ]);
    expect(filterPresets(LIBRARY, 'bright').map((entry) => entry.index)).toEqual([2]);
    expect(filterPresets(LIBRARY, 'hall vocal').map((entry) => entry.index)).toEqual([0]);
    expect(filterPresets(LIBRARY, '')).toHaveLength(3);
  });

  it('⛔ puts a preset on as one undo step, and says the mark the PROJECT holds for it', async () => {
    // ▶ The owner's note on the samples (2026-11-15): *the preset mark isn't saved with the
    // project*. The name and the edited mark were this window's memory. They are the backend's
    // answer now: the panel a write answers with says which preset the device wears and
    // whether it was edited since (`wavelyne_app::factory::worn`).
    answers = { factory_presets: LIBRARY };
    vi.mocked(callBackendResult).mockResolvedValue({
      value: changed('reverb', { name: 'Glass Cathedral', edited: false }),
    });
    useRack.setState({ panelFor: DEVICE, panel: panelOf('reverb') });
    const onParam = vi.fn();
    face('reverb', controls('reverb'), onParam);
    await settle();
    const trigger = screen.getByTestId('reverb-presets');
    expect(trigger).not.toBeDisabled();
    // ⚠ Nothing worn yet: the trigger names no preset.
    expect(trigger.textContent).not.toContain('Glass Cathedral');
    fireEvent.click(trigger);
    const search = screen.getByTestId('reverb-presets-search');
    // ⛔ Searchable: one word narrows the list to the presets that carry it.
    fireEvent.change(search, { target: { value: 'cathedral' } });
    expect(screen.queryByTestId('reverb-presets-option-0')).toBeNull();
    fireEvent.change(search, { target: { value: '' } });
    expect(screen.getByTestId('reverb-presets-sheet').textContent).toContain('room');
    fireEvent.click(screen.getByTestId('reverb-presets-option-2'));
    await settle();
    expect(callBackendResult).toHaveBeenCalledTimes(1);
    expect(callBackendResult).toHaveBeenCalledWith('factory_apply', {
      track: TRACK,
      device: DEVICE,
      index: 2,
    });
    expect(screen.getByTestId('reverb-presets').textContent).toContain('Glass Cathedral');
    expect(screen.queryByTestId('reverb-presets-edited')).toBeNull();
    // ⛔ A control moves through the one door, and the door's answer says the preset is edited.
    fireEvent.keyDown(screen.getByTestId('param-mix'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalled();
    expect(screen.queryByTestId('reverb-presets-edited')).toBeNull();
    act(() => {
      landParamChanged(DEVICE, changed('reverb', { name: 'Glass Cathedral', edited: true }));
    });
    expect(screen.getByTestId('reverb-presets-edited')).toBeInTheDocument();
    // ⛔ Put back (an undo, the knob returned): the answer says unchanged, and so does the face.
    act(() => {
      landParamChanged(DEVICE, changed('reverb', { name: 'Glass Cathedral', edited: false }));
    });
    expect(screen.queryByTestId('reverb-presets-edited')).toBeNull();
  });

  it('⛔ a project opened again still says which preset a device wears, and that it was edited', async () => {
    // ⚠ No press at all in this window: the panel the project opens with carries the mark.
    answers = { factory_presets: LIBRARY };
    useRack.setState({
      panelFor: DEVICE,
      panel: panelOf('reverb', { name: 'Velvet Hall', edited: true }),
    });
    face('reverb');
    await settle();
    expect(screen.getByTestId('reverb-presets').textContent).toContain('Velvet Hall');
    expect(screen.getByTestId('reverb-presets-edited')).toBeInTheDocument();
  });

  it('works by keyboard: arrows move, Enter puts one on, Escape closes to the trigger', async () => {
    answers = { factory_presets: LIBRARY };
    vi.mocked(callBackendResult).mockResolvedValue({ value: { seam: {}, panel: null } });
    face('reverb');
    await settle();
    fireEvent.click(screen.getByTestId('reverb-presets'));
    const search = screen.getByTestId('reverb-presets-search');
    fireEvent.keyDown(search, { key: 'ArrowDown' });
    fireEvent.keyDown(search, { key: 'Enter' });
    await settle();
    // ⚠ By category: Velvet Hall, Glass Cathedral (hall), then Tight Booth (room).
    expect(callBackendResult).toHaveBeenCalledWith(
      'factory_apply',
      expect.objectContaining({ index: 2 }),
    );
    fireEvent.click(screen.getByTestId('reverb-presets'));
    fireEvent.keyDown(screen.getByTestId('reverb-presets-search'), { key: 'Escape' });
    expect(screen.queryByTestId('reverb-presets-sheet')).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId('reverb-presets'));
  });

  it('says why it cannot open on a device with no library', async () => {
    answers = { factory_presets: [] };
    face('delay');
    await settle();
    expect(screen.getByTestId('delay-presets')).toBeDisabled();
  });

  it('⛔ the card says the preset the project holds for it, and edited when the project says so', async () => {
    answers = { factory_presets: LIBRARY, time_view: viewOf('reverb') };
    const card = cardFor('reverb');
    // ⚠ The rack the card is drawn from, as `device_rack` answers it before and after.
    const rackOf = (cards: DeviceCard[]) => ({
      track: TRACK,
      cards,
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    });
    useRack.setState({ view: rackOf([card]) });
    vi.mocked(callBackendResult).mockResolvedValue({
      value: {
        ...changed('reverb', { name: 'Velvet Hall', edited: false }),
        panel: { ...panelOf('reverb', { name: 'Velvet Hall', edited: false }), id: card.id },
      },
    });
    const { rerender } = render(<RackCard id={card.id} />);
    await settle();
    expect(screen.queryByTestId(`device-preset-said-${card.id}`)).toBeNull();
    fireEvent.click(screen.getByTestId(`device-presets-${card.id}`));
    fireEvent.click(screen.getByTestId(`device-presets-${card.id}-option-0`));
    await settle();
    rerender(<RackCard id={card.id} />);
    const said = screen.getByTestId(`device-preset-said-${card.id}`);
    expect(said.textContent).toBe('Velvet Hall');
    expect(said).toHaveAttribute('data-edited', 'false');
    // ⛔ A knob turned on the CARD (no panel open): its answer marks the card's preset edited.
    act(() => {
      landParamChanged(card.id, {
        ...changed('reverb'),
        panel: { ...panelOf('reverb', { name: 'Velvet Hall', edited: true }), id: card.id },
      });
    });
    expect(screen.getByTestId(`device-preset-said-${card.id}`)).toHaveAttribute(
      'data-edited',
      'true',
    );
    expect(screen.getByTestId(`device-preset-said-${card.id}`).textContent).toContain(
      'Velvet Hall',
    );
  });

  it('⛔ a card read from a project opened again wears its preset, edited or not', async () => {
    answers = { factory_presets: LIBRARY, time_view: viewOf('reverb') };
    showCard({ ...cardFor('reverb'), presetName: 'Tight Booth', presetEdited: true });
    await settle();
    const card = cardFor('reverb');
    const said = screen.getByTestId(`device-preset-said-${card.id}`);
    expect(said.textContent).toContain('Tight Booth');
    expect(said).toHaveAttribute('data-edited', 'true');
  });
});

/**
 * A note as the engine answers it (`wavelyne_app::noteview`): struck, falling while the key is
 * held for a second, gone half a second after — 96 bins over two seconds, dB under its loudest.
 */
function noteOf(over: Partial<NoteView> = {}): NoteView {
  const bins = 96;
  const fall = (floor: number) =>
    Array.from({ length: bins }, (_, at) => Math.max(floor, -(at / bins) * 70));
  return {
    note: 60,
    heldS: 1,
    spanS: 2,
    whole: fall(-96),
    low: fall(-96).map((db) => db - 3),
    mid: fall(-96).map((db) => db - 6),
    high: fall(-96).map((db) => db - 18),
    ...over,
  };
}

/** A stock instrument's card, as the rack answers one: no look of its own. */
function instrumentCard(over: Partial<DeviceCard> = {}): DeviceCard {
  return {
    ...cardFor('reverb'),
    name: 'Grand Piano',
    domain: 'instrument',
    typeId: 'keys.0',
    knobs: [],
    ...over,
  };
}

describe('⛔ an instrument’s card draws the note it plays', () => {
  // ▶ The owner's note on the look's samples (2026-11-15): *an instrument card with no picture
  // (Grand Piano) leaves its body empty — instruments need a picture too*.

  it('asks the engine for its note and draws it: the shape, where the key comes up, its span', async () => {
    answers = { note_view: noteOf(), factory_presets: [] };
    const card = instrumentCard();
    showCard(card);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('note_view', { track: TRACK, device: card.id });
    // ⚠ An instrument is no time device: it is never sent a hit.
    expect(callBackend).not.toHaveBeenCalledWith('time_view', expect.anything());
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture).toHaveAttribute('data-family', 'instrument');
    expect(picture).toHaveAttribute('data-size', 'card');
    expect(picture.getAttribute('aria-label')).not.toBe('');
    const whole = screen.getByTestId(`device-picture-${card.id}-whole`);
    expect(whole.querySelectorAll('path')).toHaveLength(2);
    for (const path of whole.querySelectorAll('path')) {
      expect(path.getAttribute('d')).toMatch(/^M[\d.]+ [\d.]+/);
    }
    // ⛔ The key comes up at one second of two: the mark stands at the plot's middle.
    const release = screen.getByTestId(`device-picture-${card.id}-release`);
    expect(Number(release.querySelector('line')?.getAttribute('x1'))).toBeCloseTo(236 / 2, 0);
    expect(picture.querySelector('.wavelyne-look-span-text')?.textContent).toBe('2 s');
  });

  it('⛔ draws what the ENGINE answered: another note is another shape', async () => {
    answers = { note_view: noteOf(), factory_presets: [] };
    const card = instrumentCard();
    showCard(card);
    await settle();
    const shape = () =>
      screen
        .getByTestId(`device-picture-${card.id}-whole`)
        .querySelector('.wavelyne-look-band-line')
        ?.getAttribute('d');
    const struck = shape();
    cleanup();
    // ⚠ A swell: quiet at the start, loudest at the end.
    answers = {
      note_view: noteOf({ whole: Array.from({ length: 96 }, (_, at) => -60 + (at / 95) * 60) }),
      factory_presets: [],
    };
    showCard(card);
    await settle();
    expect(shape()).not.toBe(struck);
  });

  it('⛔ says “No sound yet” for an instrument that sounds nothing, and draws no shape', async () => {
    // ⚠ A sampler holding no file: the engine answers a note with no bins.
    answers = {
      note_view: noteOf({ whole: [], low: [], mid: [], high: [], spanS: 0, heldS: 0 }),
      factory_presets: [],
    };
    const card = instrumentCard({ name: 'Wavelyne Sampler', typeId: 'sampler' });
    showCard(card);
    await settle();
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture.textContent).toContain('No sound yet');
    expect(picture.querySelectorAll('path')).toHaveLength(0);
    expect(screen.queryByTestId(`device-picture-${card.id}-release`)).toBeNull();
  });

  it('draws nothing but its waiting line before the engine answers', async () => {
    answers = { factory_presets: [] };
    const card = instrumentCard();
    showCard(card);
    await settle();
    const picture = screen.getByTestId(`device-picture-${card.id}`);
    expect(picture.textContent).toContain('Waiting for the engine');
    expect(picture.querySelectorAll('path')).toHaveLength(0);
  });

  it('a pluck that has died before its release shows no release', () => {
    render(<NotePicture view={noteOf({ heldS: 1, spanS: 0.5 })} size="card" testId="note" />);
    expect(screen.queryByTestId('note-release')).toBeNull();
    expect(screen.getByTestId('note-whole').querySelectorAll('path')).toHaveLength(2);
  });

  it('an effect with no look of its own asks for no picture and draws none', async () => {
    answers = { factory_presets: [] };
    const card = instrumentCard({ name: 'Wavelyne EQ', domain: 'audio', typeId: 'eq' });
    showCard(card);
    await settle();
    expect(screen.queryByTestId(`device-picture-${card.id}`)).toBeNull();
    expect(callBackend).not.toHaveBeenCalledWith('note_view', expect.anything());
    expect(callBackend).not.toHaveBeenCalledWith('time_view', expect.anything());
  });

  it('a hosted instrument is the vendor’s: no picture of ours is drawn over it', async () => {
    answers = { factory_presets: [] };
    const { typeId: _none, ...hosted } = instrumentCard({ badge: 'VST3', vendor: 'Someone' });
    showCard(hosted);
    await settle();
    expect(screen.queryByTestId(`device-picture-${hosted.id}`)).toBeNull();
    expect(callBackend).not.toHaveBeenCalledWith('note_view', expect.anything());
  });

  it('large, on a face: the three bands, the level grid, the ruler, the release named, the note played', () => {
    render(<NotePicture view={noteOf()} size="face" testId="note" />);
    const picture = screen.getByTestId('note');
    expect(picture).toHaveAttribute('data-size', 'face');
    const bands = [...picture.querySelectorAll('.wavelyne-look-band')].map((band) =>
      band.getAttribute('data-band'),
    );
    expect(bands).toEqual(['low', 'mid', 'high']);
    expect(picture.querySelector('.wavelyne-look-grid')).not.toBeNull();
    expect(screen.getByTestId('look-ruler')).toBeInTheDocument();
    expect(screen.getByTestId('note-release').textContent).toBe('Release');
    // ⚠ Middle C, as the piano roll names it.
    expect(screen.getByTestId('note-note').textContent).toBe('C4');
  });

  it('⛔ the engine’s own notes: a piano is struck and falls, a pad swells', () => {
    // ⚠ The fixture's notes are the engine's (`wavelyne_app::lookview`'s fixture test holds
    // them to the factory's Grand Piano and Warm Pad), so this draws what the app draws.
    const notes = (fixture as unknown as { note: Record<'piano' | 'pad', NoteView> }).note;
    const loudest = (view: NoteView) => view.whole.indexOf(Math.max(...view.whole));
    const seconds = (view: NoteView, bin: number) => (bin / view.whole.length) * view.spanS;
    expect(notes.piano.whole).toHaveLength(96);
    expect(notes.pad.whole).toHaveLength(96);
    expect(seconds(notes.pad, loudest(notes.pad))).toBeGreaterThan(
      seconds(notes.piano, loudest(notes.piano)),
    );
    for (const [key, view] of Object.entries(notes)) {
      const { unmount } = render(<NotePicture view={view} size="card" testId={`note-${key}`} />);
      const drawn = screen.getByTestId(`note-${key}-whole`).querySelectorAll('path');
      expect(drawn).toHaveLength(2);
      // ⚠ Every figure of the path a number: a NaN from the engine never reaches the pen.
      for (const path of drawn) expect(path.getAttribute('d')).not.toMatch(/NaN|Infinity/);
      unmount();
    }
  });

  it('one linear window is one window: a delay’s axis is it', () => {
    const view = viewOf('delay');
    const delay = delayAxis(view, 700);
    const plain = linearAxis(view.spanS, 700);
    expect(plain.ticks).toEqual(delay.ticks);
    expect(plain.split).toBeNull();
    expect(plain.x(view.spanS / 2)).toBeCloseTo(350, 6);
    // ⚠ Clamped at both ends, and a span of nothing never divides by it.
    expect(plain.x(-1)).toBe(0);
    expect(plain.x(view.spanS * 2)).toBe(700);
    expect(Number.isFinite(linearAxis(0, 700).x(0.2))).toBe(true);
  });
});
