/**
 * ⛔⛔ **WAVELYNE GLIDE'S FACE: THE SLIDE LANE** — TASK-449 (Freally Playmaker's FR-012): one
 * step per grid step of the bars chosen, each named with what it does; a press moves it on (Slide →
 * Hold → Skip), the whole lane written on the lane read (once more if it moved) and read back;
 * the bars and the step are the panel's own controls; the arrows move between the steps; the
 * chosen step's time; and the rule said where the lane does not decide.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { GlideLane } from '../../bindings/GlideLane';
import type { PanelParam } from '../../bindings/PanelParam';
import { callBackend } from '../../lib/backend';
import { kitPick, kitValue } from '../../test/kit';
import { violations } from '../../test/axe';
import { panelParam } from '../../test/devices';
import { GlideFace } from './GlideFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

function lane(): GlideLane {
  return {
    steps: Array.from({ length: 64 }, () => 'slide'),
    scale: Array.from({ length: 64 }, () => 100),
    bezier: [0.3, 0, 0.2, 1],
  };
}

/** Glide's controls: the rule first (0), Lane Bars at 11 and Lane Grid at 12, as the device has them. */
function params({ rule = 5, bars = 1, grid = 0 } = {}): PanelParam[] {
  const out = Array.from({ length: 14 }, (_, at) => panelParam(`c${String(at)}`, 0));
  out[0] = panelParam('rule', rule);
  out[11] = panelParam('lane_bars', bars);
  out[12] = panelParam('lane_grid', grid, ['1/16', '1/8', '1/4']);
  return out;
}

let held: GlideLane = lane();

beforeEach(() => {
  held = lane();
  // ⚠ The device as the face sees it: what was set is what is read back.
  vi.mocked(callBackend).mockImplementation((command: string, args?: unknown) => {
    if (command === 'glide_lane_get') return Promise.resolve(structuredClone(held) as never);
    if (command === 'glide_lane_set') {
      held = structuredClone((args as { lane: GlideLane }).lane);
      return Promise.resolve({ seam: undefined, panel: null } as never);
    }
    return Promise.resolve(undefined as never);
  });
});

afterEach(() => {
  vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

async function shown(
  options: { rule?: number; bars?: number; grid?: number } = {},
  onParam = vi.fn(),
) {
  render(<GlideFace track="t1" device="d1" params={params(options)} onParam={onParam} />);
  await settle();
  return onParam;
}

function sent(): { basedOn: GlideLane; lane: GlideLane }[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([command]) => command === 'glide_lane_set')
    .map(([, args]) => args as { basedOn: GlideLane; lane: GlideLane });
}

describe('Wavelyne Glide’s lane', () => {
  it('⛔ draws one step per grid step of the bars chosen, each named with what it does', async () => {
    held.steps[9] = 'skip';
    await shown({ bars: 2, grid: 1 });
    const steps = screen.getAllByRole('button', { name: /^Bar \d, step \d+: / });
    expect(steps).toHaveLength(16);
    expect(screen.getByTestId('glide-step-10').getAttribute('aria-label')).toBe(
      'Bar 2, step 2: Skip',
    );
    expect(screen.getByTestId('glide-step-10').dataset.value).toBe('skip');
    expect(screen.getByRole('group', { name: 'Bar 2' })).toBeTruthy();
    expect(kitValue('glide-bars')).toBe('2');
    expect(kitValue('glide-grid')).toBe('1');
  });

  it('⛔ a press moves a step on — the whole lane, one write on the lane read, read back', async () => {
    await shown();
    fireEvent.click(screen.getByTestId('glide-step-2'));
    await settle();
    const [write] = sent();
    expect(write?.basedOn).toEqual(lane());
    expect(write?.lane.steps[1]).toBe('hold');
    expect(write?.lane.steps.filter((step) => step !== 'slide')).toHaveLength(1);
    expect(write?.lane.bezier, 'the curve went with it untouched').toEqual(lane().bezier);
    const reads = vi
      .mocked(callBackend)
      .mock.calls.filter(([command]) => command === 'glide_lane_get');
    expect(reads.length, 'the lane was not read back from the device').toBe(2);
    expect(screen.getByTestId('glide-step-2').dataset.value, 'read back').toBe('hold');
    fireEvent.click(screen.getByTestId('glide-step-2'));
    await settle();
    expect(sent()[1]?.lane.steps[1]).toBe('skip');
  });

  it('⛔ the bars and the step are the panel’s own controls', async () => {
    const onParam = await shown();
    kitPick('glide-bars', '3');
    expect(onParam).toHaveBeenCalledWith(11, 3);
    kitPick('glide-grid', '2');
    expect(onParam).toHaveBeenCalledWith(12, 2);
  });

  it('⛔ the arrows move between the steps, left to right in time; Home and End go to the ends', async () => {
    await shown();
    const first = screen.getByTestId('glide-step-1');
    act(() => {
      first.focus();
    });
    fireEvent.keyDown(first, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(screen.getByTestId('glide-step-2'));
    expect(screen.getByTestId('glide-step-2').tabIndex).toBe(0);
    fireEvent.keyDown(document.activeElement as Element, { key: 'End' });
    expect(document.activeElement).toBe(screen.getByTestId('glide-step-16'));
    fireEvent.keyDown(document.activeElement as Element, { key: 'Home' });
    expect(document.activeElement).toBe(first);
  });

  it('⛔ the chosen step’s time, 25–400 %', async () => {
    await shown();
    act(() => {
      screen.getByTestId('glide-step-3').focus();
    });
    const field = screen.getByRole('spinbutton', { name: 'Step 3 time' });
    fireEvent.change(field, { target: { value: '50' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await settle();
    expect(sent()[0]?.lane.scale[2]).toBe(50);
    expect(sent()[0]?.lane.scale[1]).toBe(100);
  });

  it('⛔ where the lane does not decide, it says so and offers to', async () => {
    const onParam = await shown({ rule: 1 });
    expect(screen.getByTestId('glide-rule-note').textContent).toContain('Slide On');
    fireEvent.click(screen.getByTestId('glide-use-lane'));
    expect(onParam).toHaveBeenCalledWith(0, 5);
  });

  it('⛔ a write the device answers "moved" goes once more on the lane it holds', async () => {
    await shown();
    const theirs = lane();
    theirs.steps[7] = 'skip';
    let first = true;
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'glide_lane_get')
        return Promise.resolve(structuredClone(first ? held : theirs) as never);
      if (command === 'glide_lane_set') {
        if (first) {
          first = false;
          return Promise.resolve({ moved: true } as never);
        }
        return Promise.resolve({ seam: undefined, panel: null } as never);
      }
      return Promise.resolve(undefined as never);
    });
    fireEvent.click(screen.getByTestId('glide-step-1'));
    await settle();
    const writes = sent();
    expect(writes).toHaveLength(2);
    expect(writes[1]?.basedOn).toEqual(theirs);
    expect(writes[1]?.lane.steps[7]).toBe('skip');
    expect(writes[1]?.lane.steps[0]).toBe('hold');
  });

  it('⛔ a lane refused is said', async () => {
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'glide_lane_get' ? held : undefined) as never),
    );
    await shown();
    fireEvent.click(screen.getByTestId('glide-step-1'));
    await settle();
    expect(screen.getByText('That lane was not saved: the device would not read it.')).toBeTruthy();
  });
});

describe.each(['dark', 'light'] as const)('⛔ axe over Glide’s face — %s theme', (theme) => {
  it('finds nothing, the lane deciding or not', async () => {
    document.documentElement.dataset.theme = theme;
    await shown({ rule: 1, bars: 4, grid: 0 });
    expect(await violations()).toEqual([]);
  });
});
