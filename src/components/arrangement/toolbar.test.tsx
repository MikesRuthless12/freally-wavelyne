/**
 * ⛔⛔ **THE ARRANGEMENT'S TOOLBAR, LAID OUT** — TASK-437I (direction C): one row
 * of icon caps, a segmented tool switch and dropdowns; no rendered key (the
 * timeline gets the room); every control still there, named, its tooltip the
 * kit's (name and shortcut), its test id kept. Coverage id: `@arrange.toolbar`.
 */

import { act, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { emptyView } from '../../test/arrangement';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { Arrangement } = await import('./Arrangement');

beforeEach(() => {
  resetArrangementForTest();
  act(() => {
    useArrangement.setState({ view: emptyView(), selection: ['c1', 'c2'] });
  });
});

afterEach(() => {
  resetArrangementForTest();
});

describe('⛔ the toolbar in the new style', () => {
  it('⛔ is one named toolbar with no rendered key in it', () => {
    render(<Arrangement />);
    const bar = screen.getByRole('toolbar', { name: /arrangement tools/i });
    expect(bar.querySelector('.wavelyne-hard-button')).toBeNull();
  });

  it('⛔ the tools are one segmented switch of eight, each named with a tooltip', () => {
    render(<Arrangement />);
    const tools = screen.getByRole('radiogroup', { name: /tool/i });
    const radios = within(tools).getAllByRole('radio');
    expect(radios.map((radio) => radio.getAttribute('aria-label'))).toEqual([
      'Select',
      'Draw',
      'Paint',
      'Erase',
      'Mute',
      'Slip',
      'Cut',
      'Audition',
    ]);
    for (const radio of radios) expect(radio.getAttribute('data-tip')).toBeTruthy();
    // ⚠ The shortcuts the table gives them are said in their tooltips.
    // ⛔ FL Studio's letters (TASK-437S): the blade moved from B to C, B is the paint's.
    const keys = {
      pointer: 'V',
      draw: 'P',
      paint: 'B',
      erase: 'D',
      mute: 'T',
      slip: 'S',
      blade: 'C',
      audition: 'Y',
    };
    for (const [tool, key] of Object.entries(keys)) {
      expect(screen.getByTestId(`arrangement-tool-${tool}`)).toHaveAttribute('data-tip-key', key);
    }
  });

  it('⛔ the snap and the metre are dropdowns', () => {
    render(<Arrangement />);
    for (const id of ['arrangement-snap', 'arrangement-metre']) {
      expect(screen.getByTestId(id)).toHaveAttribute('aria-haspopup', 'listbox');
    }
  });

  it('⛔ every other control is an icon cap with its name and tooltip — nothing lost', () => {
    render(<Arrangement />);
    for (const id of [
      'arrangement-picker-toggle',
      'arrangement-zoom-out',
      'arrangement-zoom-in',
      'arrangement-fit',
      'arrangement-follow',
      'arrangement-reroll',
      'arrangement-add-marker',
      'arrangement-import',
      'arrangement-lyrics',
      'arrangement-arrange',
      'arrangement-bounce',
    ]) {
      const control = screen.getByTestId(id);
      expect(control, id).toHaveClass('wavelyne-kit-cap');
      expect(control.getAttribute('aria-label'), id).toBeTruthy();
      expect(control.getAttribute('data-tip'), id).toBeTruthy();
    }
    // ⚠ Bounce says how many it will turn into audio.
    expect(screen.getByTestId('arrangement-bounce').getAttribute('aria-label')).toMatch(/2/);
    expect(screen.getByTestId('arrangement-tempo')).toBeInTheDocument();
  });

  it('⚠ disabled means disabled, and says why', () => {
    render(<Arrangement />);
    const importer = screen.getByTestId('arrangement-import');
    expect(importer).toBeDisabled();
    expect(importer.getAttribute('data-tip')).toMatch(/audio track/i);
  });
});
