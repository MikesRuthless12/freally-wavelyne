/**
 * ⛔ **The editor's formula: a factory pick fills the draft, Apply sends it** — 676's release
 * check (2026-11-23): the release sweep saw the factory menu store nothing and call nothing, which
 * is right, since it only fills the draft its own Apply sends. This holds what the sweep cannot.
 */
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { FormulaEntry } from '../../../bindings/FormulaEntry';
import { FormulaTool } from './TableEditor';

const FORMULAS: FormulaEntry[] = [
  { name: 'Sine', harmonics: false, text: 'sin(2*pi*x)' },
  { name: 'Saw partials', harmonics: true, text: '1/n' },
];

afterEach(cleanup);

describe('⛔ the formula’s factory menu', () => {
  it('fills the draft and its domain, stores nothing, and Apply sends that draft', async () => {
    const run = vi.fn();
    render(<FormulaTool frame={3} run={run} formulas={FORMULAS} held={null} />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('wt-editor-formula-factory'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(
        within(screen.getByRole('listbox')).getByRole('option', { name: 'Saw partials' }),
      );
      await Promise.resolve();
    });
    expect(run).not.toHaveBeenCalled();
    expect(screen.getByTestId('wt-editor-formula-text')).toHaveProperty('value', '1/n');
    await act(async () => {
      fireEvent.click(screen.getByTestId('wt-editor-formula-apply'));
      await Promise.resolve();
    });
    expect(run).toHaveBeenCalledWith({ op: 'formula', text: '1/n', harmonics: true });
  });
});
