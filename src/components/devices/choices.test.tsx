/**
 * ⛔⛔ **A device's choices, in the producer's own language** — charter rule 6. Every stock
 * device's modes, styles and shapes read in English in every language: the panel drew
 * `param.choices` exactly as the backend sent them.
 *
 * ▶ The keys come from the backend (`PanelParam.choiceKeys`); `choices.ts` turns them into
 * strings, and every control that shows a choice draws through it. ⚠ The strings here are
 * planted in the catalogue by this file, so the test says what the PANEL does with a key and not
 * what one translator wrote; `locales.test.ts` holds that every real key resolves in all 18.
 */

import { cleanup, render, renderHook, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { PanelParam } from '../../bindings/PanelParam';
import { panelParam } from '../../test/devices';

import {
  choiceLabel,
  choiceLabels,
  choiceOptions,
  useChoiceLabel,
  useChoiceLabels,
} from './choices';
import { DevicePanel } from './DevicePanel';
import { ParamKnob } from './ParamKnob';

/** A shape selector over three choices, the last with no key yet. */
function shape(value = 0): PanelParam {
  return panelParam('shape', value, ['Low Shelf', 'Bell', 'Brand New'], {
    name: 'Shape',
    labelKey: 'shape',
    choiceKeys: ['testLowShelf', 'testBell', 'testBrandNew'],
  });
}

function panelOf(params: readonly PanelParam[]): DevicePanelView {
  return {
    id: 'device-1',
    typeId: 'channel_strip',
    name: 'Wavelyne Channel Strip',
    whatItIs: 'fast four-band channel-strip EQ',
    latencySamples: 0,
    latencyMs: 0,
    params: [...params],
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
  };
}

beforeAll(() => {
  // ⚠ Planted, not the shipped strings: the third key is left out on purpose.
  i18n.addResource('de', 'translation', 'controlChoices.testLowShelf', 'Tiefen-Kuhschwanz');
  i18n.addResource('de', 'translation', 'controlChoices.testBell', 'Glocke');
});

beforeEach(async () => {
  await i18n.changeLanguage('de');
});

afterEach(async () => {
  cleanup();
  await i18n.changeLanguage('en');
});

describe('choiceLabel', () => {
  it('says each choice in the language, by the key the backend gave it', () => {
    const t = i18n.getFixedT('de');
    expect(choiceLabel(t, shape(), 0)).toBe('Tiefen-Kuhschwanz');
    expect(choiceLabels(t, shape())).toEqual(['Tiefen-Kuhschwanz', 'Glocke', 'Brand New']);
  });

  it('⛔ falls back to the English choice, never to the key', () => {
    const t = i18n.getFixedT('de');
    // A key no catalogue has yet, and a control whose keys did not come at all.
    expect(choiceLabel(t, shape(), 2)).toBe('Brand New');
    expect(choiceLabel(t, { choices: ['Bell'], choiceKeys: [] }, 0)).toBe('Bell');
    // ⚠ Past the end is nothing, not `undefined` drawn as text.
    expect(choiceLabel(t, shape(), 9)).toBe('');
  });

  it('keeps the INDEX as each option’s value', () => {
    expect(choiceOptions(i18n.getFixedT('de'), shape())).toEqual([
      { value: '0', label: 'Tiefen-Kuhschwanz' },
      { value: '1', label: 'Glocke' },
      { value: '2', label: 'Brand New' },
    ]);
  });
});

describe('the hooks a face draws with', () => {
  it('say the choice a control stands at, or any one named, in the language', () => {
    expect(renderHook(() => useChoiceLabel(shape(1))).result.current).toBe('Glocke');
    expect(renderHook(() => useChoiceLabel(shape(1), 0)).result.current).toBe('Tiefen-Kuhschwanz');
    expect(renderHook(() => useChoiceLabels(shape())).result.current).toEqual([
      'Tiefen-Kuhschwanz',
      'Glocke',
      'Brand New',
    ]);
  });
});

describe('the panel draws every choice through it', () => {
  it('⛔ a selector’s options read in the language, and still send the index', async () => {
    const onParam = vi.fn();
    render(
      <DevicePanel panel={panelOf([shape(1)])} enabled onBypass={vi.fn()} onParam={onParam} />,
    );
    const select = screen.getByTestId('param-shape');
    const options = [...select.querySelectorAll('option')].map((option) => option.textContent);
    expect(options).toEqual(['Tiefen-Kuhschwanz', 'Glocke', 'Brand New']);
    await userEvent.selectOptions(select, 'Tiefen-Kuhschwanz');
    expect(onParam).toHaveBeenCalledWith(0, 0);
  });

  it('a knob over a selector reads its choice in the language', () => {
    render(<ParamKnob param={shape(1)} onChange={vi.fn()} testId="knob" />);
    expect(screen.getByTestId('knob')).toHaveAttribute('aria-valuetext', 'Glocke');
  });
});
