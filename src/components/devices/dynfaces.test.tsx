/**
 * ⛔⛔ **THE FACES OF PHASE M12'S BAND AND GATE DEVICES** — TASK-635: Wavelyne Multiband,
 * De-Esser, Gate, Smart Gate and Transient Shaper. Each draws every one of its controls (the
 * registry's own list, `dynfaces.fixture.json`) in its groups, detail behind tabs, so the panel's
 * grid stands aside; each turns a control through the one door; each draws its device now from
 * what the engine measured, and nothing before; its toggles are the kit's (the four looks), no
 * inline cursor, its colours the themes' tokens.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PanelParam } from '../../bindings/PanelParam';
import { callBackend } from '../../lib/backend';
import { resetFaces, useFaces, type LiveFace } from '../../state/faces';
import { usePanels } from '../../state/panels';
import {
  contrastRatio,
  resolveColour,
  stripComments,
  themeDeclarations,
} from '../../styles/tokens.parse';
import { violations } from '../../test/axe';
import { DeEsserFace } from './DeEsserFace';
import fixture from './dynfaces.fixture.json';
import { GateFace, SmartGateFace } from './GateFaces';
import { MultibandFace } from './MultibandFace';
import { OWN_CONTROLS } from './ownControls';
import { TransientShaperFace } from './TransientShaperFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

type Device = keyof typeof fixture;

const DEVICE = 'dev-1';

/** A device's controls as the panel holds them, each at its default unless `over` says. */
function controls(device: Device, over: Record<string, number> = {}): PanelParam[] {
  return fixture[device].map((spec) => {
    const value = over[spec.id] ?? spec.default;
    return {
      ...spec,
      value,
      travel: 0.5,
      readout: String(value),
      readoutFine: String(value),
      detent: null,
      // The choices' catalogue keys (work/choices-i18n) are not in the fixture: English names.
      choiceKeys: [],
    };
  });
}

/** Where a control sits in its device's list — the index `onParam` is sent. */
function indexOf(device: Device, id: string): number {
  return fixture[device].findIndex((spec) => spec.id === id);
}

/** ⚠ The engine's answer to `device_readings`, per test. */
let readings: (number | null)[] | null | undefined;

beforeEach(() => {
  readings = undefined;
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve((command === 'device_readings' ? readings : undefined) as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
  resetFaces();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

/** Every control test id now on screen, under `prefix`. */
function seen(prefix: string, into: Set<string>): void {
  for (const element of document.querySelectorAll(`[data-testid^="${prefix}-"]`)) {
    into.add(element.getAttribute('data-testid')?.slice(prefix.length + 1) ?? '');
  }
}

/** Clicks each tab of the tab list `testId`, collecting what each shows. */
function everyTab(testId: string, then: () => void): void {
  const list = screen.getByTestId(testId);
  const count = within(list).getAllByRole('tab').length;
  for (let at = 0; at < count; at += 1) {
    fireEvent.click(within(screen.getByTestId(testId)).getAllByRole('tab')[at] as HTMLElement);
    then();
  }
}

/** A live face the engine answered, with a spectrum in and out and one block. */
function liveFace(levelIn = 0.1, reductionDb = 6): LiveFace {
  const entry = { frames: 128, levelIn, levelOut: levelIn / 2, reductionDb };
  return {
    device: DEVICE,
    history: [entry],
    latest: entry,
    bandsIn: Array.from({ length: 61 }, () => -40),
    bandsOut: Array.from({ length: 61 }, () => -36),
    scope: [],
    correlation: null,
    sampleRate: 48_000,
    tempo: 120,
    beatsPerBar: 4,
    beatUnit: 4,
    lost: 0,
    at: 0,
  };
}

/** Shows `face` as the engine's own, after the face has mounted (and asked for it). */
async function hear(face: LiveFace): Promise<void> {
  await act(async () => {
    useFaces.setState({ faces: { [DEVICE]: face }, full: false });
    await Promise.resolve();
  });
}

describe('⛔ every control drawn, so the panel’s grid stands aside', () => {
  it('the five faces own their controls', () => {
    for (const id of ['multiband', 'de_esser', 'gate', 'smart_gate', 'transient_shaper']) {
      expect(OWN_CONTROLS.has(id)).toBe(true);
    }
  });

  it('Wavelyne Multiband: all 166, a band at a time, its detail and the device’s behind tabs', () => {
    render(
      <MultibandFace
        device={DEVICE}
        params={controls('multiband', { bands: 6 })}
        onParam={() => undefined}
      />,
    );
    expect(screen.getByTestId('face-multiband')).toBeTruthy();
    const found = new Set<string>();
    everyTab('multiband-bands', () =>
      everyTab('multiband-band-tabs', () => seen('multiband-param', found)),
    );
    everyTab('multiband-device-tabs', () => seen('multiband-param', found));
    const missing = fixture.multiband.map((spec) => spec.id).filter((id) => !found.has(id));
    expect(missing).toEqual([]);
    expect(fixture.multiband).toHaveLength(166);
  });

  it('Wavelyne Gate: all 23, the sidechain, the stereo and the output behind tabs', () => {
    render(<GateFace device={DEVICE} params={controls('gate')} onParam={() => undefined} />);
    const found = new Set<string>();
    everyTab('gate-tabs', () => seen('gate-param', found));
    expect(fixture.gate.map((spec) => spec.id).filter((id) => !found.has(id))).toEqual([]);
    for (const group of ['gate-opening', 'gate-timing'])
      expect(screen.getByTestId(group)).toBeTruthy();
  });

  it('Wavelyne Smart Gate: all 16 in four groups', () => {
    render(
      <SmartGateFace device={DEVICE} params={controls('smart_gate')} onParam={() => undefined} />,
    );
    const found = new Set<string>();
    seen('smart-gate-param', found);
    expect(fixture.smart_gate.map((spec) => spec.id).filter((id) => !found.has(id))).toEqual([]);
    for (const group of ['opening', 'timing', 'key', 'output'])
      expect(screen.getByTestId(`smart-gate-${group}`)).toBeTruthy();
  });

  it('Wavelyne De-Esser: all 19 in five groups', () => {
    render(<DeEsserFace device={DEVICE} params={controls('de_esser')} onParam={() => undefined} />);
    const found = new Set<string>();
    seen('de-esser-param', found);
    expect(fixture.de_esser.map((spec) => spec.id).filter((id) => !found.has(id))).toEqual([]);
    for (const group of ['finding', 'band', 'timing', 'stereo', 'quality'])
      expect(screen.getByTestId(`de-esser-${group}`)).toBeTruthy();
  });

  it('Wavelyne Transient Shaper: all 35 in use, its envelope, bands and stereo behind tabs', () => {
    render(
      <TransientShaperFace
        device={DEVICE}
        params={controls('transient_shaper', { bands: 4 })}
        onParam={() => undefined}
      />,
    );
    const found = new Set<string>();
    everyTab('transient-tabs', () => seen('transient-param', found));
    // ⛔ The retired ten (no live patent, 2026-12-05) are drawn nowhere; every other one is.
    const inUse = fixture.transient_shaper.filter((spec) => !('retired' in spec && spec.retired));
    expect(inUse).toHaveLength(35);
    expect(inUse.map((spec) => spec.id).filter((id) => !found.has(id))).toEqual([]);
    for (const spec of fixture.transient_shaper.filter((each) => !inUse.includes(each))) {
      expect(found.has(spec.id), spec.id).toBe(false);
    }
  });

  it('a band out of use is not drawn: the crossovers and bands follow the count', () => {
    render(
      <MultibandFace
        device={DEVICE}
        params={controls('multiband', { bands: 2 })}
        onParam={() => undefined}
      />,
    );
    expect(within(screen.getByTestId('multiband-bands')).getAllByRole('tab')).toHaveLength(2);
    expect(screen.getByTestId('multiband-param-crossover_1')).toBeTruthy();
    expect(screen.queryByTestId('multiband-param-crossover_2')).toBeNull();
  });

  it('the Up and Down mode says where it splits, and three bands', () => {
    render(
      <MultibandFace
        device={DEVICE}
        params={controls('multiband', { mode: 1, bands: 6 })}
        onParam={() => undefined}
      />,
    );
    expect(within(screen.getByTestId('multiband-bands')).getAllByRole('tab')).toHaveLength(3);
    expect(screen.getByTestId('multiband-fixed-split').textContent).toMatch(/88 Hz/);
    expect(screen.queryByTestId('multiband-param-crossover_1')).toBeNull();
  });
});

describe('⛔ each control turned through the one door', () => {
  it('the Multiband’s chosen band: its tab, then its own control', () => {
    const onParam = vi.fn();
    render(<MultibandFace device={DEVICE} params={controls('multiband')} onParam={onParam} />);
    fireEvent.click(
      within(screen.getByTestId('multiband-bands')).getByRole('tab', { name: 'Band 3' }),
    );
    const threshold = screen.getByTestId('multiband-param-band3_threshold');
    expect(threshold.getAttribute('aria-label')).toBe('Threshold');
    fireEvent.keyDown(threshold, { key: 'ArrowUp' });
    expect(onParam.mock.calls[0]?.[0]).toBe(indexOf('multiband', 'band3_threshold'));
    fireEvent.click(screen.getByTestId('multiband-param-band3_state-2'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('multiband', 'band3_state'), 2);
    fireEvent.click(screen.getByTestId('multiband-param-band3_down'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('multiband', 'band3_down'), 0);
  });

  it('a press on a band in the picture chooses it', () => {
    render(
      <MultibandFace device={DEVICE} params={controls('multiband')} onParam={() => undefined} />,
    );
    fireEvent.click(screen.getByTestId('multiband-map-band-1'));
    expect(screen.getByTestId('multiband-band').getAttribute('data-band')).toBe('1');
    expect(
      within(screen.getByTestId('multiband-bands'))
        .getByRole('tab', { name: 'Band 2' })
        .getAttribute('aria-selected'),
    ).toBe('true');
  });

  it('the Gate: its style, its threshold, its listen toggle and its sidechain', () => {
    const onParam = vi.fn();
    render(<GateFace device={DEVICE} params={controls('gate')} onParam={onParam} />);
    fireEvent.keyDown(screen.getByTestId('gate-param-threshold'), { key: 'ArrowUp' });
    expect(onParam.mock.calls[0]?.[0]).toBe(indexOf('gate', 'threshold'));
    fireEvent.click(screen.getByTestId('gate-param-listen'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('gate', 'listen'), 1);
    fireEvent.click(screen.getByTestId('gate-param-trigger-1'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('gate', 'trigger'), 1);
  });

  it('the Smart Gate, the De-Esser and the Transient Shaper', () => {
    const onParam = vi.fn();
    const { unmount } = render(
      <SmartGateFace device={DEVICE} params={controls('smart_gate')} onParam={onParam} />,
    );
    fireEvent.click(screen.getByTestId('smart-gate-param-style-3'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('smart_gate', 'style'), 3);
    unmount();
    const second = render(
      <DeEsserFace device={DEVICE} params={controls('de_esser')} onParam={onParam} />,
    );
    fireEvent.click(screen.getByTestId('de-esser-param-detection-1'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('de_esser', 'detection'), 1);
    second.unmount();
    render(
      <TransientShaperFace
        device={DEVICE}
        params={controls('transient_shaper')}
        onParam={onParam}
      />,
    );
    fireEvent.click(screen.getByTestId('transient-param-delta'));
    expect(onParam).toHaveBeenLastCalledWith(indexOf('transient_shaper', 'delta'), 1);
    fireEvent.keyDown(screen.getByTestId('transient-param-attack'), { key: 'ArrowUp' });
    expect(onParam.mock.calls.at(-1)?.[0]).toBe(indexOf('transient_shaper', 'attack'));
  });
});

describe('⛔ the device now: drawn from what the engine measured, and nothing before', () => {
  it('nothing at all while the engine has said nothing', async () => {
    render(<GateFace device={DEVICE} params={controls('gate')} onParam={() => undefined} />);
    await settle();
    expect(screen.queryByTestId('gate-now')).toBeNull();
    expect(screen.queryByTestId('gate-key-band')).toBeNull();
  });

  it('the Gate open, its detector against both thresholds, its figures; the key band over the sound', async () => {
    readings = [-1.5, -30, 1, -6, -7.5, 0, 0, 0];
    render(
      <GateFace
        device={DEVICE}
        params={controls('gate', { threshold: -40, hysteresis: 6 })}
        onParam={() => undefined}
      />,
    );
    await settle();
    expect(callBackend).toHaveBeenCalledWith('device_readings', { device: DEVICE });
    expect(screen.getByTestId('gate-open').textContent).toBe('Open');
    expect(screen.getByTestId('gate-detector-fill').getAttribute('data-share')).toBe('0.625');
    expect(screen.getByTestId('gate-detector-threshold').style.insetInlineStart).toBe('50%');
    expect(screen.getByTestId('gate-detector-close').style.insetInlineStart).toBe('42.5%');
    expect(screen.getByTestId('gate-now-gain').textContent).toBe('−1.5 dB');
    expect(screen.getByTestId('gate-now-out').textContent).toBe('−7.5 dB');
    expect(screen.queryByTestId('gate-key-band')).toBeNull();
    await hear(liveFace());
    expect(screen.getByTestId('gate-key-band')).toBeTruthy();
  });

  it('the Multiband: each band’s gain, a cut down and a lift up, and its figure', async () => {
    render(
      <MultibandFace device={DEVICE} params={controls('multiband')} onParam={() => undefined} />,
    );
    await settle();
    expect(screen.getByTestId('multiband-map')).toBeTruthy();
    expect(screen.queryByTestId('multiband-map-gain-0')).toBeNull();
    expect(screen.queryByTestId('multiband-gains')).toBeNull();
    readings = [-4, 0, 2, -0.5, 0, 0, 4, 0];
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 130));
    });
    await settle();
    expect(screen.getByTestId('multiband-map-gain-0').getAttribute('data-way')).toBe('cut');
    expect(screen.getByTestId('multiband-map-gain-2').getAttribute('data-way')).toBe('lift');
    expect(screen.getByTestId('multiband-gain-0').textContent).toBe('−4.0 dB');
    expect(screen.getByTestId('multiband-gain-2').textContent).toBe('+2.0 dB');
    // ⚠ Four bands in use: the fifth and sixth slots are not drawn.
    expect(screen.queryByTestId('multiband-gain-4')).toBeNull();
    await hear(liveFace());
    expect(screen.getByTestId('multiband-map-spectrum-out')).toBeTruthy();
  });

  it('the De-Esser: an s found by the voice, its band level, what it takes', async () => {
    readings = [-18, -5.3, 1, 0.4, 8160, 0, 0, 0];
    render(
      <DeEsserFace
        device={DEVICE}
        params={controls('de_esser', { detection: 1 })}
        onParam={() => undefined}
      />,
    );
    await settle();
    expect(screen.getByTestId('de-esser-sibilant').textContent).toBe('Sibilant');
    expect(screen.getByTestId('de-esser-now-level').textContent).toBe('−18.0 dB');
    expect(screen.getByTestId('de-esser-now-taking').textContent).toBe('−5.3 dB');
    expect(screen.getByTestId('de-esser-detector-readout').textContent).toBe('−18.0 dB');
  });

  it('the Transient Shaper: its shaping, its peak, and over full scale with the guard off', async () => {
    readings = [4.5, 0, 1.2, 1.1, -3, -2, 0, 0];
    render(
      <TransientShaperFace
        device={DEVICE}
        params={controls('transient_shaper', { clip_guard: 0 })}
        onParam={() => undefined}
      />,
    );
    await settle();
    expect(screen.getByTestId('transient-now-gain').textContent).toBe('+4.5 dB');
    expect(screen.getByTestId('transient-now-peak').textContent).toBe('1.1 dB');
    expect(screen.queryByTestId('transient-now-guard')).toBeNull();
    expect(screen.getByTestId('transient-over').textContent).toMatch(/\+1\.2 dB/);
  });

  it('the Smart Gate: nothing while the engine has said nothing', async () => {
    render(
      <SmartGateFace device={DEVICE} params={controls('smart_gate')} onParam={() => undefined} />,
    );
    await settle();
    expect(screen.queryByTestId('smart-gate-now')).toBeNull();
    expect(screen.queryByTestId('smart-gate-key-band')).toBeNull();
  });

  it('the Smart Gate: its own readings — open, its detector against both thresholds, its figures', async () => {
    // ⛔ #51 (the gap faces/m12-b left): the Smart Gate reads out what its engine measured, in
    // `Wavelyne Gate`'s slots, drawn by the Gate's own part — not the faces' generic level.
    readings = [-6, -20, 1, -18, -24, 0, 0, 0];
    render(
      <SmartGateFace
        device={DEVICE}
        params={controls('smart_gate', { threshold: -40, hysteresis: 6 })}
        onParam={() => undefined}
      />,
    );
    await settle();
    expect(callBackend).toHaveBeenCalledWith('device_readings', { device: DEVICE });
    expect(screen.getByTestId('smart-gate-open').textContent).toBe('Open');
    expect(screen.getByTestId('smart-gate-detector-fill').getAttribute('data-share')).toBe('0.750');
    expect(screen.getByTestId('smart-gate-detector-threshold').style.insetInlineStart).toBe('50%');
    expect(screen.getByTestId('smart-gate-detector-close').style.insetInlineStart).toBe('42.5%');
    expect(screen.getByTestId('smart-gate-now-gain').textContent).toBe('−6.0 dB');
    expect(screen.getByTestId('smart-gate-now-out').textContent).toBe('−24.0 dB');
    await hear(liveFace());
    expect(screen.getByTestId('smart-gate-key-band')).toBeTruthy();
  });

  it('the Smart Gate closed says so', async () => {
    readings = [-40, -55, 0, -50, -90, 0, 0, 0];
    render(
      <SmartGateFace device={DEVICE} params={controls('smart_gate')} onParam={() => undefined} />,
    );
    await settle();
    expect(screen.getByTestId('smart-gate-open').textContent).toBe('Closed');
  });
});

describe('⛔ the fleet’s rules', () => {
  const FACES = [
    () => (
      <MultibandFace
        device={DEVICE}
        params={controls('multiband', { bands: 6 })}
        onParam={() => undefined}
      />
    ),
    () => <GateFace device={DEVICE} params={controls('gate')} onParam={() => undefined} />,
    () => (
      <SmartGateFace device={DEVICE} params={controls('smart_gate')} onParam={() => undefined} />
    ),
    () => <DeEsserFace device={DEVICE} params={controls('de_esser')} onParam={() => undefined} />,
    () => (
      <TransientShaperFace
        device={DEVICE}
        params={controls('transient_shaper', { bands: 4 })}
        onParam={() => undefined}
      />
    ),
  ];

  it('every toggle is the kit’s icon toggle (its pip and the four looks), and no inline cursor', () => {
    for (const Face of FACES) {
      const { container, unmount } = render(<Face />);
      for (const toggle of container.querySelectorAll('[aria-pressed]')) {
        expect(toggle.className).toBe('wavelyne-kit-cap');
        expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
      }
      for (const element of container.querySelectorAll<HTMLElement>('*')) {
        expect(element.style.cursor).toBe('');
      }
      unmount();
    }
  });

  it('every pressable thing is a real control with a name, and the tabs show their panels', () => {
    for (const Face of FACES) {
      const { container, unmount } = render(<Face />);
      for (const button of container.querySelectorAll('button')) {
        const named =
          (button.getAttribute('aria-label') ?? '').trim() !== '' ||
          (button.textContent ?? '').trim() !== '';
        expect(named).toBe(true);
      }
      for (const tab of container.querySelectorAll('[role="tab"][aria-selected="true"]')) {
        const panel = container.querySelector(
          `#${CSS.escape(tab.getAttribute('aria-controls') ?? '')}`,
        );
        expect(panel?.getAttribute('role')).toBe('tabpanel');
      }
      unmount();
    }
  });

  it('their stylesheets are the themes’ tokens only, logical, and ask for the hand only where a press acts', () => {
    for (const sheet of ['faceParts.css', 'dynfaces.css']) {
      const css = stripComments(readFileSync(join(__dirname, sheet), 'utf8'));
      expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
      expect(css).not.toMatch(/\b(?:rgb|rgba|hsl|hsla)\(/);
      expect(css).not.toMatch(/\b(?:margin|padding|border)-(?:left|right)\b|\b(?:left|right)\s*:/);
      for (const match of css.matchAll(/cursor:\s*([\w-]+)/g)) expect(match[1]).toBe('pointer');
      // ⚠ No toggle look of their own: the kit's caps carry the four looks.
      expect(css).not.toMatch(/aria-pressed|aria-checked|data-on/);
    }
  });

  it.each(['dark', 'light'] as const)(
    '%s theme: no WCAG 2.1 A or AA violation on any face, its detail tabs open',
    async (theme) => {
      document.documentElement.dataset.theme = theme;
      try {
        for (const Face of FACES) {
          const { container, unmount } = render(<Face />);
          expect(await violations(container)).toEqual([]);
          unmount();
        }
      } finally {
        delete document.documentElement.dataset.theme;
      }
    },
    // ⚠ Axe over every face with its tabs open: its own time limit, as b5eecd4a gave the M13 faces'
    // second axe check (lost in the 2026-11-26 recovery).
    30_000,
  );

  /** [ink, ground, the least ratio, why the pair is drawn]: a graphic or a state 3:1 (1.4.11). */
  const PAIRS = [
    ['--color-display-ink', '--color-display-bg', 3, 'a band’s cut, a meter’s level'],
    ['--color-signal', '--color-display-bg', 3, 'a band’s lift'],
    ['--color-warning', '--color-display-bg', 3, 'a threshold, a crossover'],
  ] as const;
  const dark = themeDeclarations('dark');
  const light = themeDeclarations('light');
  for (const theme of ['dark', 'light'] as const) {
    for (const [ink, ground, least, why] of PAIRS) {
      it(`${theme}: ${ink} on ${ground} ≥ ${String(least)}:1 — ${why}`, () => {
        const mapping = theme === 'dark' ? new Map<string, string>() : light;
        const fg = resolveColour(ink, dark, mapping);
        const bg = resolveColour(ground, dark, mapping);
        expect(fg, ink).not.toBeNull();
        expect(bg, ground).not.toBeNull();
        if (fg === null || bg === null) return;
        expect(contrastRatio(fg, bg)).toBeGreaterThanOrEqual(least);
      });
    }
  }
});
