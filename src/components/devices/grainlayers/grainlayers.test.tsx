/**
 * ⛔⛔ **WAVELYNE GRAIN LAYERS' FACE** — TASK-465 and TASK-466: every one of its 199 controls
 * reachable and named; the drill moved by the keys on a named slider; a factory preset, the
 * explorer's previewed file, a layer's embedding and the budget, each through its own command;
 * and, where the engine must stand still (every WebKit, which jsdom reads as), the cross-section
 * drawn once with its ring its own and no frame loop.
 */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { GrainLayersView } from '../../../bindings/GrainLayersView';
import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { usePreview } from '../../../state/preview';
import { panelParam } from '../../../test/devices';
import { OWN_CONTROLS } from '../ownControls';
import { bytesText } from './bytes';
import { GrainLayersFace } from './GrainLayersFace';
import fixture from './section.fixture.json';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const IDS = fixture.ids as readonly string[];
const DEFAULTS = (fixture.cases[0]?.values ?? []) as readonly number[];

/** The selectors' choices, as the registry lists them. */
function choicesOf(id: string): string[] {
  if (id === 'kernel') return ['Gaussian', 'Raised Cosine', 'Triangular', 'Flat-Top'];
  if (id === 'normalise') return ['Equal Power', 'Equal Amplitude', 'None'];
  if (id === 'weight_to') return ['Amplitude', 'Density', 'Both'];
  if (id === 'erosion_clock') return ['Free', 'Sync', 'Per Note'];
  if (id === 'crack') return ['Off', 'On'];
  if (id === 'window') return ['Hann', 'Tukey', 'Gaussian', 'Trapezoid', 'Exponential'];
  if (id === 'quality') return ['Draft', 'Normal', 'High'];
  if (id === 'voice_steal') return ['Oldest', 'Quietest', 'Released First'];
  if (id === 'pressure_to')
    return ['Off', 'Drill', 'Erosion', 'Level', 'Grain Size', 'Density', 'Spray'];
  if (/^lfo\d_shape$/.test(id))
    return ['Sine', 'Triangle', 'Saw', 'Square', 'Gliding Random', 'Sample and Hold'];
  if (/^lfo\d_sync$/.test(id))
    return ['Free', '4 bars', '2 bars', '1 bar', '1/2', '1/4', '1/8', '1/16'];
  if (/^mod\d+_source$/.test(id))
    return [
      'Off',
      'LFO 1',
      'LFO 2',
      'LFO 3',
      'LFO 4',
      'Envelope 1',
      'Envelope 2',
      'Velocity',
      'Key',
      'Mod Wheel',
      'Pressure',
      'Slide',
      'Random',
    ];
  if (/^mod\d+_target$/.test(id))
    return [
      'Drill',
      'Kernel Width',
      'Erosion',
      'Uplift',
      'Fold',
      'Throw',
      'Sharpness',
      'Scan Speed',
      'Pitch',
      'Grain Size',
      'Density',
      'Spray',
      'Jitter',
      'Pan',
      'Level',
    ];
  return [];
}

const PARAMS: PanelParam[] = IDS.map((id, index) => {
  const choices = choicesOf(id);
  return panelParam(id, DEFAULTS[index] ?? 0, choices, {
    max: choices.length > 0 ? choices.length - 1 : 100,
    taper: choices.length > 0 ? 'stepped' : 'linear',
    travel: 0.5,
  });
});

function viewWith(change: Partial<GrainLayersView> = {}): GrainLayersView {
  return {
    layers: Array.from({ length: 8 }, (_, slot) => ({
      slot,
      file: slot < 3 ? `layer-${slot + 1}.wav` : null,
      missing: false,
      embedded: false,
      factory: false,
      sounds: slot < 3,
      bytes: slot < 3 ? 4 * 1024 * 1024 : 0,
    })),
    used: 12 * 1024 * 1024,
    limit: 1024 ** 3,
    preset: null,
    presets: [
      { id: 'basalt-drone', name: 'Basalt Drone' },
      { id: 'deep-time', name: 'Deep Time' },
    ],
    ...change,
  };
}

let view = viewWith();

beforeEach(() => {
  view = viewWith();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'grain_layers_view') return Promise.resolve(view as never);
    if (command === 'grain_layers_preset')
      return Promise.resolve({ seam: undefined, panel: null } as never);
    return Promise.resolve(undefined as never);
  });
  vi.mocked(callBackendResult).mockImplementation((command: string) =>
    Promise.resolve({ value: (command === 'grain_layers_find' ? [true, view] : view) as never }),
  );
  // ⚠ jsdom has no canvas: a context that will not make, quietly, as a GPU-less machine's.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => null);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.clearAllMocks();
  usePreview.setState({ loaded: null });
});

async function shown(onParam = vi.fn()) {
  render(<GrainLayersFace track="t1" device="d1" params={PARAMS} onParam={onParam} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return onParam;
}

/** Every control drawn now, by id. */
function drawn(): string[] {
  return [...document.querySelectorAll('[data-testid^="grain-param-"]')].map((node) =>
    (node.getAttribute('data-testid') ?? '').slice('grain-param-'.length),
  );
}

/** Choose `label` in the dropdown `testId`. */
async function choose(testId: string, label: RegExp) {
  await act(async () => {
    fireEvent.click(screen.getByTestId(testId));
    await Promise.resolve();
  });
  await act(async () => {
    fireEvent.click(screen.getByRole('option', { name: label }));
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('Wavelyne Grain Layers’ face', () => {
  it('⛔ draws every one of its 199 controls, a layer, an LFO and an envelope at a time', async () => {
    await shown();
    const seen = new Set(drawn());
    for (let layer = 2; layer <= 8; layer += 1) {
      await choose('grain-layers-which', new RegExp(`Layer ${layer}\\b`));
      drawn().forEach((id) => seen.add(id));
    }
    for (const lfo of ['2', '3', '4']) {
      await act(async () => {
        fireEvent.click(
          within(screen.getByTestId('grain-layers-which-lfo')).getByRole('radio', { name: lfo }),
        );
        await Promise.resolve();
      });
      drawn().forEach((id) => seen.add(id));
    }
    await act(async () => {
      fireEvent.click(screen.getByRole('tab', { name: /Envelopes/ }));
      await Promise.resolve();
    });
    drawn().forEach((id) => seen.add(id));
    await act(async () => {
      fireEvent.click(
        within(screen.getByTestId('grain-layers-which-envelope')).getByRole('radio', { name: '2' }),
      );
      await Promise.resolve();
    });
    drawn().forEach((id) => seen.add(id));
    await act(async () => {
      fireEvent.click(screen.getByRole('tab', { name: /Mod matrix/ }));
      await Promise.resolve();
    });
    drawn().forEach((id) => seen.add(id));
    const missing = IDS.filter((id) => !seen.has(id));
    expect(missing, `never drawn: ${missing.join(', ')}`).toEqual([]);
    expect(IDS.filter((id) => seen.has(id))).toHaveLength(199);
    // ⚠ And the panel's own grid stands aside: no second copy of each.
    expect(OWN_CONTROLS.has('grain_layers')).toBe(true);
  });

  it('⛔ moves the drill by the keys, on a slider that names the layer it is in', async () => {
    const onParam = await shown();
    const slider = screen.getByRole('slider', { name: /Cross-section/ });
    expect(slider.getAttribute('aria-valuetext')).toMatch(/Drill at 25 %, in layer \d/);
    fireEvent.keyDown(slider, { key: 'ArrowDown' });
    expect(onParam).toHaveBeenLastCalledWith(0, 26);
    fireEvent.keyDown(slider, { key: 'PageUp' });
    expect(onParam).toHaveBeenLastCalledWith(0, 15);
    fireEvent.keyDown(slider, { key: 'End' });
    expect(onParam).toHaveBeenLastCalledWith(0, 100);
  });

  it('⛔ C6 (488.2): draws a layer in the cross-section only where the device has audio for it', async () => {
    // ▶ The face drew a layer wherever a file was named or a factory layer lay, so a layer whose
    // file is gone, with nothing under it, stood in the column and moved the drill's layer —
    // though the device plays nothing there. ⚠ A gone file over a factory layer does sound (the
    // device plays the preset's layer), so it is the bridge's `sounds` the face reads.
    const gone = (sounds: boolean) =>
      viewWith({
        layers: viewWith().layers.map((layer) =>
          layer.slot === 0 ? { ...layer, file: 'gone.wav', missing: true, sounds } : layer,
        ),
      });
    // Layers 1 to 3 equally thick, the drill at 25 %: in the first layer that sounds.
    view = gone(false);
    const { unmount } = render(
      <GrainLayersFace track="t1" device="d1" params={PARAMS} onParam={vi.fn()} />,
    );
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const slider = () => screen.getByRole('slider', { name: /Cross-section/ });
    expect(slider().getAttribute('aria-valuetext'), 'a gone file with nothing under it').toBe(
      'Drill at 25 %, in layer 2',
    );
    unmount();
    view = gone(true);
    await shown();
    expect(slider().getAttribute('aria-valuetext'), 'a gone file over a factory layer').toBe(
      'Drill at 25 %, in layer 1',
    );
  });

  it('⛔ puts a factory preset on in one command', async () => {
    await shown();
    await choose('grain-layers-preset', /Deep Time/);
    expect(callBackend).toHaveBeenCalledWith('grain_layers_preset', {
      track: 't1',
      device: 'd1',
      preset: 'deep-time',
    });
    expect(screen.getByTestId('grain-layers-said').textContent).toMatch(/Deep Time/);
  });

  it('⛔ puts the explorer’s previewed file on the chosen layer — and refuses with nothing previewed', async () => {
    await shown();
    const take = screen.getByTestId('grain-layers-take');
    expect(take).toHaveProperty('disabled', true);
    fireEvent.click(take);
    expect(callBackendResult).not.toHaveBeenCalledWith('grain_layers_take', expect.anything());
    act(() => {
      usePreview.setState({
        loaded: { label: 'kick.wav', kind: 'file', path: 'C:/Samples/kick.wav' },
      });
    });
    await choose('grain-layers-which', /Layer 3\b/);
    await act(async () => {
      fireEvent.click(screen.getByTestId('grain-layers-take'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('grain_layers_take', {
      track: 't1',
      device: 'd1',
      slot: 2,
      path: 'C:/Samples/kick.wav',
    });
  });

  it('⛔ chooses a file in the system’s dialog for the chosen layer', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('grain-layers-choose'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('grain_layers_pick', {
      track: 't1',
      device: 'd1',
      slot: 0,
    });
  });

  it('⛔ keeps a layer inside the project as a toggle the backend answers', async () => {
    await shown();
    const toggle = screen.getByTestId('grain-layers-embed');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    view = viewWith({
      layers: viewWith().layers.map((layer) =>
        layer.slot === 0 ? { ...layer, embedded: true } : layer,
      ),
    });
    await act(async () => {
      fireEvent.click(toggle);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('grain_layers_embed', {
      track: 't1',
      device: 'd1',
      slot: 0,
      embed: true,
    });
    expect(screen.getByTestId('grain-layers-embed').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByText('Inside the project')).toBeTruthy();
  });

  it('⛔ shows the budget, and a moved file’s find-again only where it is missing', async () => {
    view = viewWith({
      layers: viewWith().layers.map((layer) =>
        layer.slot === 0 ? { ...layer, missing: true } : layer,
      ),
    });
    await shown();
    expect(screen.getByTestId('grain-layers-used').textContent).toBe('12.0 MiB');
    expect(screen.getByTestId('grain-layers-limit').textContent).toBe('1.00 GiB');
    expect(screen.getByText('Its file is missing')).toBeTruthy();
    await act(async () => {
      fireEvent.click(screen.getByTestId('grain-layers-find'));
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('grain_layers_find', {
      track: 't1',
      device: 'd1',
      slot: 0,
    });
    expect(screen.getByTestId('grain-layers-said').textContent).toBe('Found it again.');
    expect(bytesText(512)).toBe('512 B');
    expect(bytesText(2048)).toBe('2 KiB');
  });

  it('⛔ draws a choice as a dropdown where a language’s word would not fit a segment', async () => {
    // ▶ The pick read the English choices alone, so Erosion Clock's Free, Sync and Per Note drew a
    // segmented switch — and its Russian, Синхронизация, crowded the segment it was given. With
    // the shipped keys it is a dropdown in every language; a list with no translation that fits
    // in English stays a switch.
    const keyed = PARAMS.map((param) =>
      param.id === 'erosion_clock' ? { ...param, choiceKeys: ['free', 'sync', 'perNote'] } : param,
    );
    render(<GrainLayersFace track="t1" device="d1" params={keyed} onParam={vi.fn()} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const clock = screen.getByTestId('grain-param-erosion_clock');
    expect(clock.getAttribute('role')).not.toBe('radiogroup');
    expect(clock.getAttribute('aria-haspopup')).toBe('listbox');
    expect(screen.getByTestId('grain-param-quality').getAttribute('role')).toBe('radiogroup');
  });

  it('⛔ stands still under WebKit: no frame loop, its own ring, and it says so', async () => {
    const frames = vi.spyOn(window, 'requestAnimationFrame');
    await shown();
    const canvas = screen.getByTestId('grain-layers-canvas');
    expect(canvas.getAttribute('data-still')).toBe('true');
    expect(canvas.getAttribute('data-ring')).toBe('canvas');
    expect(screen.getByText(/Standing still/)).toBeTruthy();
    expect(frames).not.toHaveBeenCalled();
    // ⚠ The keyboard's focus — not a press's — rings it, drawn by the canvas.
    act(() => {
      canvas.focus();
    });
    expect(canvas.getAttribute('data-ringed')).toBe('true');
    act(() => {
      canvas.blur();
    });
    fireEvent.pointerDown(canvas, { button: 0, pointerId: 1 });
    act(() => {
      canvas.focus();
    });
    expect(canvas.getAttribute('data-ringed')).toBeNull();
    frames.mockRestore();
  });
});
