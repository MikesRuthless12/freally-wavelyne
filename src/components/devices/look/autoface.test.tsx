/**
 * ⛔⛔ **NO STOCK DEVICE DRAWS THE PLAIN GRID** — TASK-991 and TASK-992 (the owner, 2026-11-16:
 * *"now can you have the rest of my stock plugins look that good? and can you create the face
 * and UI cards of all of them"*).
 *
 * A stock device with no face of its own is drawn by the one look face from the look worked out
 * for it (`LookPanelFace`, `auto.ts`): its head, its picture, its main row and its detail, from
 * the engine's own controls (`roster.json`). Every control it has is on the face, each turned
 * through the one door; one section draws no tab rail; a run of alike units is shown a unit at a
 * time; a device that draws no picture keeps no empty screen; and its panel is as wide as its
 * face, in its family's accent.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { Face } from '../../../bindings/Face';
import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend } from '../../../lib/backend';
import { NEED_SPECTRUM, NEED_STEREO, type FaceReading } from '../../../lib/faceBridge';
import { facesWanted, publishFaces, resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import { resetPluginsForTest, useRack } from '../../../state/plugins';
import { stripComments } from '../../../styles/tokens.parse';

import { FAMILIES } from './families';
import { LookPanelFace } from './LookPanelFace';
import { forgetLibraries } from './parts';
import { forgetPresetRefusals } from './presetMark';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly face: Face;
  readonly params: readonly PanelParam[];
}

const ROSTER = JSON.parse(readFileSync(join(__dirname, 'roster.json'), 'utf8')) as {
  readonly devices: Readonly<Record<string, RosterDevice>>;
};

function deviceOf(type: string): RosterDevice {
  const device = ROSTER.devices[type];
  if (device === undefined) throw new Error(`${type} is not on the roster`);
  return device;
}

beforeEach(() => {
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation(() => Promise.resolve(undefined as never));
  forgetLibraries();
  forgetPresetRefusals();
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

/** `type`'s face as the rack hands it to its panel. Answers the door every control turns. */
function showFace(type: string) {
  const device = deviceOf(type);
  const onParam = vi.fn();
  render(
    <LookPanelFace
      typeId={type}
      headline={device.face.headline}
      domain={device.domain}
      visual={device.face.visual}
      track="track-1"
      device="dev-1"
      name={device.name}
      params={device.params}
      onParam={onParam}
    />,
  );
  return { device, onParam };
}

/** Every control id the face shows now. */
function shown(): Set<string> {
  return new Set(
    [...document.querySelectorAll('.wavelyne-look-cell[data-control]')].map(
      (cell) => cell.getAttribute('data-control') ?? '',
    ),
  );
}

/**
 * ⛔ Every control of the device found on its face, walking the detail: each tab of the rail,
 * each kind and each unit of a run. Answers the ids never found.
 */
function unreached(type: string, ids: readonly string[]): string[] {
  const found = new Set<string>();
  const sweep = () => {
    for (const id of shown()) found.add(id);
  };
  const units = () => {
    // ⚠ By what it is (`.wavelyne-look-units`), never by a test id ending `-units`: the tab
    // of a section named *Units* ends so too.
    for (const picker of document.querySelectorAll('.wavelyne-look-units')) {
      const base = (picker.getAttribute('data-testid') ?? '').replace(/-units$/, '');
      const kinds = screen.queryByTestId(`${base}-kind`)?.querySelectorAll('[role="radio"]') ?? [];
      const each = kinds.length === 0 ? [null] : [...kinds];
      for (const kind of each) {
        if (kind !== null) fireEvent.click(kind);
        const live = screen.getByTestId(`${base}-units`);
        const count = Number(live.getAttribute('data-count') ?? '1');
        for (let unit = 1; unit <= count; unit += 1) {
          const pick = screen.getByTestId(`${base}-unit`);
          const caps = pick.querySelectorAll('[role="radio"]');
          const cap = caps[unit - 1];
          if (cap !== undefined) fireEvent.click(cap);
          else {
            const select = pick.querySelector('select') ?? pick;
            fireEvent.change(select, { target: { value: String(unit) } });
          }
          sweep();
        }
      }
    }
  };
  sweep();
  const tabs = screen.queryByTestId(`${type}-tabs`)?.querySelectorAll('[role="tab"]') ?? [];
  if (tabs.length === 0) units();
  for (const tab of tabs) {
    fireEvent.click(tab);
    sweep();
    units();
  }
  return ids.filter((id) => !found.has(id));
}

describe('⛔ a stock device with no face of its own wears the look', () => {
  it('draws its head, its picture, its main row and its detail, in its family', async () => {
    const { device } = showFace('section_compressor');
    await settle();
    const face = screen.getByTestId('face-section_compressor');
    expect(face).toHaveAttribute('data-family', 'dynamics');
    expect(face).toHaveAttribute('data-pictured', 'true');
    // ⚠ The picture's screen is there, waiting for the engine: nothing drawn without it.
    const picture = screen.getByTestId('section_compressor-picture');
    expect(picture).toHaveAttribute('data-size', 'face');
    expect(picture.textContent).toContain('Waiting for the engine');
    // ⛔ The main row: its headline knobs, large, each named.
    const main = screen.getByTestId('section_compressor-main');
    const cells = main.querySelectorAll('.wavelyne-look-cell');
    expect(cells).toHaveLength(3);
    expect([...cells].map((cell) => cell.getAttribute('data-control'))).toEqual([
      'threshold',
      'ratio',
      'attack',
    ]);
    for (const cell of cells) {
      expect(cell).toHaveAttribute('data-size', 'main');
      expect(cell.querySelector('.wavelyne-look-name')?.textContent?.trim()).not.toBe('');
    }
    // ⛔ The detail: every other control, under a title, and no tab rail for one section.
    expect(screen.getByTestId('section_compressor-sections')).toBeInTheDocument();
    expect(screen.queryByTestId('section_compressor-tabs')).toBeNull();
    const section = screen.getByTestId('section_compressor-section-controls');
    expect(section).toHaveAttribute('role', 'group');
    expect(section.getAttribute('aria-label')).toBe('Controls');
    expect(section.querySelectorAll('.wavelyne-look-cell')).toHaveLength(device.params.length - 3);
    // ⛔ And the preset menu is on its head, as on every look face.
    expect(screen.getByTestId('section_compressor-presets')).toBeInTheDocument();
  });

  it('⛔ a control turned reaches the device through the one door, at its own index', () => {
    const { device, onParam } = showFace('section_compressor');
    const index = device.params.findIndex((param) => param.id === 'ratio');
    fireEvent.keyDown(screen.getByTestId('param-ratio'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(index, expect.any(Number));
    // ⚠ A control of the detail, the same door.
    const knee = device.params.findIndex((param) => param.id === 'knee');
    fireEvent.keyDown(screen.getByTestId('param-knee'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(knee, expect.any(Number));
  });

  it.each([
    'section_compressor',
    'drive',
    'utility',
    'spring',
    'arpeggiator',
    'drums',
    'sub',
    'instrument_rack',
    'guitar_amp',
    'doubler',
    'cabinet',
  ])('⛔ every control %s has is on its face, behind a tab or a unit at most', (type) => {
    const { device } = showFace(type);
    const ids = device.params.filter((param) => param.retired !== true).map((param) => param.id);
    expect(unreached(type, ids)).toEqual([]);
    // ⛔ And none is drawn twice at once: a control is in one place.
    const now = [...document.querySelectorAll('.wavelyne-look-cell[data-control]')].map((cell) =>
      cell.getAttribute('data-control'),
    );
    expect(new Set(now).size).toBe(now.length);
    cleanup();
  });

  it('a run of alike units is shown a unit at a time, each under its word', () => {
    showFace('instrument_rack');
    // ⚠ Its three knobs are its main row and its eight chains its whole detail: one section,
    // so no rail to choose it by.
    expect(screen.queryByTestId('instrument_rack-tabs')).toBeNull();
    expect(screen.getByTestId('instrument_rack-section-units')).toHaveAttribute('role', 'group');
    const units = screen.getByTestId('instrument_rack-units-units');
    expect(units).toHaveAttribute('data-count', '8');
    expect(units.textContent).toContain('Chain');
    expect(shown().has('chain1_engine')).toBe(true);
    expect(shown().has('chain2_engine')).toBe(false);
    const caps = screen
      .getByTestId('instrument_rack-units-unit')
      .querySelectorAll('[role="radio"]');
    fireEvent.click(caps[1] as Element);
    expect(shown().has('chain2_engine')).toBe(true);
    expect(shown().has('chain1_engine')).toBe(false);
  });

  it('two sections are chosen by a tab rail, each under its word', () => {
    // ⚠ Wavelyne Sub wears a look written for it: its two subs, then its output.
    showFace('sub');
    const tabs = screen.getByTestId('sub-tabs').querySelectorAll('[role="tab"]');
    expect([...tabs].map((tab) => tab.textContent)).toEqual(['Subs', 'Output']);
    const first = screen.getByTestId('sub-section-subs');
    expect(first).toHaveAttribute('role', 'tabpanel');
    expect(
      [...first.querySelectorAll('.wavelyne-look-cluster-title')].map((title) => title.textContent),
    ).toEqual(['Sub 1', 'Sub 2', 'Envelope']);
    fireEvent.click(tabs[1] as Element);
    expect(screen.getByTestId('sub-section-output')).toBeInTheDocument();
    expect(shown().has('high_pass')).toBe(true);
    expect(shown().has('sub1_freq')).toBe(false);
  });

  it('⛔ a factory instrument wears the modelled synth’s face, under its own name', () => {
    // ▶ The 248 factory instruments are the modelled synth with a patch: each has its controls
    // under a type of its own, and draws its written look (its engine, its macros, its four
    // envelopes a tab each), never the worked-out one.
    const synth = deviceOf('modelled_synth');
    render(
      <LookPanelFace
        typeId="keys.0"
        headline={synth.face.headline}
        domain="instrument"
        visual={synth.face.visual}
        track="track-1"
        device="dev-1"
        name="Grand Piano"
        params={synth.params}
        onParam={vi.fn()}
      />,
    );
    const face = screen.getByTestId('face-keys.0');
    expect(face).toHaveAttribute('data-family', 'instrument');
    const tabs = screen.getByTestId('keys.0-tabs').querySelectorAll('[role="tab"]');
    expect([...tabs].map((tab) => tab.textContent)).toEqual(['Volume', 'Filter', 'Pitch', 'Pan']);
    expect(screen.getByTestId('keys.0-main').querySelectorAll('.wavelyne-look-cell')).toHaveLength(
      6,
    );
  });

  it('⛔ a note device draws what it does to a played phrase, asked of the engine', async () => {
    // ▶ TASK-679L: a note device drew no picture, its face a narrow column of controls.
    showFace('arpeggiator');
    await settle();
    const face = screen.getByTestId('face-arpeggiator');
    expect(face).toHaveAttribute('data-family', 'note');
    expect(face).toHaveAttribute('data-pictured', 'true');
    expect(screen.getByTestId('arpeggiator-picture')).toBeInTheDocument();
    // ⚠ What it is, at its head: its rate and its mode.
    const head = screen.getByTestId('arpeggiator-head');
    expect(head.querySelector('[data-control="rate"]')).not.toBeNull();
    expect(head.querySelector('[data-control="mode"]')).not.toBeNull();
    // ⛔ Its phrase is asked of the engine, and no sound picture is.
    expect(callBackend).toHaveBeenCalledWith('phrase_view', { track: 'track-1', device: 'dev-1' });
    for (const command of ['time_view', 'shape_view', 'note_view']) {
      expect(callBackend).not.toHaveBeenCalledWith(command, expect.anything());
    }
  });

  it('a device with one control has a main row of one, and no detail at all', () => {
    showFace('granular_wash');
    expect(
      screen.getByTestId('granular_wash-main').querySelectorAll('.wavelyne-look-cell'),
    ).toHaveLength(1);
    expect(screen.queryByTestId('granular_wash-sections')).toBeNull();
  });

  it('an instrument’s face asks for its note; an effect’s for the picture it declares', async () => {
    showFace('drums');
    await settle();
    expect(callBackend).toHaveBeenCalledWith('note_view', { track: 'track-1', device: 'dev-1' });
    expect(callBackend).not.toHaveBeenCalledWith('time_view', expect.anything());
    cleanup();
    vi.clearAllMocks();
    showFace('drive');
    await settle();
    expect(callBackend).toHaveBeenCalledWith('shape_view', { track: 'track-1', device: 'dev-1' });
    expect(callBackend).not.toHaveBeenCalledWith('note_view', expect.anything());
  });
});

describe('⛔ the look face’s panel, for every family', () => {
  const css = stripComments(readFileSync(join(__dirname, 'look.css'), 'utf8'));

  it('⛔ wears the one ink on its top edge, whichever family (yellow, 2026-11-17)', () => {
    // ▶ The owner: every device's colours the same, like Ableton's. ⚠ No family keeps a rule of
    // its own for the edge: one for every face.
    const selector = '.wavelyne-device:has(.wavelyne-look-face)';
    const at = css.indexOf(`${selector} {`);
    expect(at).toBeGreaterThanOrEqual(0);
    expect(css.slice(at, css.indexOf('}', at))).toContain('--look-panel-accent: var(--device-ink)');
    for (const family of FAMILIES) {
      expect(css, family).not.toContain(`.wavelyne-look-face[data-family='${family}']`);
    }
  });

  it('⛔ is as wide as its face, whatever width the device declared for the plain grid', () => {
    // ▶ A note device declares a compact panel (18 rem, `devices.css`); its face is 26 rem at
    // the least. The first photograph of one showed its head and main row cut off at the edge.
    const selector = '.wavelyne-device:has(> .wavelyne-device-body > .wavelyne-look-face)';
    const at = css.indexOf(`${selector} {`);
    expect(at).toBeGreaterThanOrEqual(0);
    expect(css.slice(at, css.indexOf('}', at))).toContain('max-inline-size: none');
    const narrow = css.indexOf(".wavelyne-look-face[data-pictured='false'] {");
    expect(narrow).toBeGreaterThanOrEqual(0);
    expect(css.slice(narrow, css.indexOf('}', narrow))).toContain('inline-size: clamp(');
  });
});

describe('⛔ a look face is live while its device plays', () => {
  // ▶ TASK-414: the plain panel drew what a device was doing as it played, and the look's
  // still picture replaced it. A look face shows itself to the engine for what its picture
  // needs, and draws the sound now on it and under it.

  /** The engine's poll for `dev-1`, as `publishFaces` takes it. */
  function plays(overrides: Partial<FaceReading> = {}) {
    act(() => {
      publishFaces(
        {
          faces: [
            {
              device: 'dev-1',
              cursor: 1,
              entries: [{ frames: 4_800, levelIn: 0.5, levelOut: 0.25, reductionDb: 6 }],
              bandsIn: null,
              bandsOut: null,
              scope: [],
              sampleRate: 48_000,
              tempo: 120,
              beatsPerBar: 4,
              beatUnit: 4,
              correlation: null,
              lost: 0,
              ...overrides,
            },
          ],
          full: false,
        },
        performance.now(),
        false,
      );
    });
  }

  /** What `dev-1` asks the engine for, all its faces together. */
  const asked = () => facesWanted().find((want) => want.device === 'dev-1')?.needs;

  it('⛔ asks the engine for what its picture is drawn against: a spectrum, the stereo field', () => {
    showFace('channel_strip');
    expect((asked() ?? 0) & NEED_SPECTRUM).toBe(NEED_SPECTRUM);
    cleanup();
    showFace('width');
    expect((asked() ?? 0) & NEED_STEREO).toBe(NEED_STEREO);
    cleanup();
    // ⚠ A delay's hit needs neither: only its levels are copied.
    showFace('tape_echo');
    expect(asked()).toBe(0);
  });

  it('⛔ a dynamics device: the sound now on its level curve, its reduction under it with its figure', async () => {
    // ⚠ A level curve the engine measured (the fixture's compressor), as its answer.
    const measured = (await import('./look.fixture.json')).default.shape.compressor;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'shape_view' ? measured : undefined) as never),
    );
    showFace('section_compressor');
    await settle();
    expect(screen.getByTestId('section_compressor-picture-levels')).toBeInTheDocument();
    // ⛔ At rest: its measured curve alone. Nothing is drawn of a sound that is not playing.
    expect(screen.queryByTestId('section_compressor-picture-now')).toBeNull();
    expect(screen.queryByTestId('section_compressor-reduction')).toBeNull();
    plays({
      entries: [
        { frames: 4_800, levelIn: 0.5, levelOut: 0.4, reductionDb: 2 },
        { frames: 4_800, levelIn: 0.6, levelOut: 0.3, reductionDb: 6 },
      ],
    });
    expect(screen.getByTestId('section_compressor-picture-now')).toBeInTheDocument();
    // ⛔ And what no still picture says: its reduction over the last seconds, on the look's own
    // screen in its family's accent, and the reduction now as a figure.
    const reduction = screen.getByTestId('section_compressor-reduction');
    expect(reduction).toHaveClass('wavelyne-look-screen');
    expect(reduction).toHaveAttribute('data-family', 'dynamics');
    expect(screen.getByTestId('section_compressor-reduction-now').textContent).toBe('−6.0 dB');
    const trace = screen.getByTestId('section_compressor-reduction-trace');
    expect(trace.querySelector('[data-part="taken"]')?.getAttribute('d') ?? '').not.toBe('');
    expect(trace.querySelector('.wavelyne-look-band-line')).not.toBeNull();
    // ⚠ Under the look's display, on the face: never in place of it.
    const face = screen.getByTestId('face-section_compressor');
    expect(face.contains(reduction)).toBe(true);
    const picture = screen.getByTestId('section_compressor-picture');
    expect(picture.compareDocumentPosition(reduction) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(
      0,
    );
    // ⚠ The plain panel's own (the old pen) are not drawn on a look face.
    for (const old of ['face-dynamics', 'face-gain-trace', 'face-level-curve']) {
      expect(screen.queryByTestId(old), old).toBeNull();
    }
  });

  it('⛔ a stereo device: its goniometer and correlation under its picture, once it plays', () => {
    showFace('width');
    expect(screen.queryByTestId('width-field')).toBeNull();
    plays({
      correlation: 0.5,
      scope: [
        [0.2, 0.1],
        [-0.3, 0.25],
        [0.1, -0.2],
      ],
    });
    const field = screen.getByTestId('width-field');
    expect(field).toHaveClass('wavelyne-look-screen');
    expect(screen.getByTestId('width-field-points')).toHaveAttribute('data-count', '3');
    expect(screen.getByTestId('width-field-correlation').textContent).toBe('+0.50');
    expect(screen.getByTestId('width-field-now')).toBeInTheDocument();
    expect(screen.getByTestId('face-width').contains(field)).toBe(true);
    for (const old of ['face-field', 'face-vectorscope', 'face-stereo-field']) {
      expect(screen.queryByTestId(old), old).toBeNull();
    }
  });

  it('a device whose picture carries its own live half draws no second picture under it', () => {
    // ⚠ An echo's level is the meter beside its hit; a curve's spectrum is behind the curve.
    for (const type of ['tape_echo', 'channel_strip', 'drive', 'resynth']) {
      showFace(type);
      plays({
        bandsIn: Array.from({ length: 31 }, () => -30),
        bandsOut: Array.from({ length: 31 }, () => -36),
      });
      for (const old of [
        'face-scope',
        'face-spectrum',
        'face-dynamics',
        'face-field',
        'face-transfer-curve',
      ]) {
        expect(screen.queryByTestId(old), `${type}: ${old}`).toBeNull();
      }
      expect(screen.queryByTestId(`${type}-reduction`), type).toBeNull();
      expect(screen.queryByTestId(`${type}-field`), type).toBeNull();
      cleanup();
      resetFaces();
    }
  });
});
