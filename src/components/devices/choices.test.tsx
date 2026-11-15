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
  choiceControlKind,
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

describe('choiceControlKind: what a face draws a control as', () => {
  // ▶ GrainLayersFace picked a segmented switch by the ENGLISH choices' lengths, so a list that
  // fitted in English drew a segment its German or Russian could not fit in. ⚠ The pick reads
  // every language's string for every choice, and the face's layout is the same in all 18.

  /** Erosion Clock's three choices, each under its own key. */
  const clock = (keys: string[]) =>
    panelParam('clock', 0, ['Free', 'Sync', 'Per Note'], { choiceKeys: keys });

  beforeAll(() => {
    // ⚠ Planted, one language each: the rest of the 18 have no string for these keys at all.
    i18n.addResource('de', 'translation', 'controlChoices.testKindSyncDe', 'Synchronisiert');
    i18n.addResource('ru', 'translation', 'controlChoices.testKindPerNoteRu', 'На каждую ноту');
    i18n.addResource('ja', 'translation', 'controlChoices.testKindSyncJa', '同期モード設定');
  });

  it('⛔ a list whose English fits but whose German does not is a dropdown', () => {
    expect(choiceControlKind(clock(['testKindFree', 'testKindSync', 'testKindPerNote']))).toBe(
      'segmented',
    );
    expect(choiceControlKind(clock(['testKindFree', 'testKindSyncDe', 'testKindPerNote']))).toBe(
      'dropdown',
    );
  });

  it('⛔ and so is one whose Russian does not', () => {
    expect(choiceControlKind(clock(['testKindFree', 'testKindSync', 'testKindPerNoteRu']))).toBe(
      'dropdown',
    );
  });

  it('⛔ reads the shipped catalogues: Erosion Clock’s Sync is Синхронизация in Russian', () => {
    expect(choiceControlKind(clock(['free', 'sync', 'perNote']))).toBe('dropdown');
  });

  it('counts a wide script’s characters twice: seven Japanese ones fill fourteen columns', () => {
    expect(choiceControlKind(clock(['testKindFree', 'testKindSyncJa', 'testKindPerNote']))).toBe(
      'dropdown',
    );
  });

  it('a string planted after a pick is read by the next one', () => {
    const late = clock(['testKindFree', 'testKindLate', 'testKindPerNote']);
    expect(choiceControlKind(late)).toBe('segmented');
    i18n.addResource('fr', 'translation', 'controlChoices.testKindLate', 'Synchronisé au tempo');
    expect(choiceControlKind(late)).toBe('dropdown');
  });

  it('keeps the rest of the rule: on and off a toggle, a number a knob, six or a long word a dropdown', () => {
    expect(choiceControlKind(panelParam('crack', 0, ['Off', 'On']))).toBe('toggle');
    expect(choiceControlKind(panelParam('level', 0))).toBe('knob');
    expect(choiceControlKind(panelParam('six', 0, ['A', 'B', 'C', 'D', 'E', 'F']))).toBe(
      'dropdown',
    );
    expect(choiceControlKind(panelParam('five', 0, ['A', 'B', 'C', 'D', 'E']))).toBe('segmented');
    expect(choiceControlKind(panelParam('long', 0, ['Exponential', 'Hann']))).toBe('dropdown');
  });
});
