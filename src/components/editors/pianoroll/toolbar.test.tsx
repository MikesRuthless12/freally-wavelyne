/**
 * ⛔⛔ **EVERY EDITOR CONTROL A SMALL ICON** — TASK-437G (the owner, 2026-11-04: *"it should be
 * more like FL Studio's where you just have a small icon for "Quantize", "Humanize", etc. not a
 * bunch of long buttons"*; his answer: *everything in the editor*).
 *
 * Every control the toolbar had is here, named (its accessible name the label, its tooltip the
 * label and the shortcut), as one row; no long key is left in the editor; axe finds nothing in
 * either theme.
 */

import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import { resetEditorForTest, useEditor } from '../../../state/editor';
import { violations } from '../../../test/axe';
import { emptyClip } from '../../../test/editor';
import { Editor } from '../Editor';

vi.mock('../../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

function open(): void {
  useEditor.setState({
    view: emptyClip({
      clip: 'clip-1',
      sourceId: 'pattern-1',
      name: 'Verse',
      lengthTicks: 3840,
      windowLengthTicks: 3840,
      ppq: 960,
      track: 'track-1',
    }),
    selection: [],
    problem: undefined,
  });
}

/** Every control the toolbar carries, by its accessible name (English). */
const NAMES = [
  'Select',
  'Draw',
  'Erase',
  'Quantize',
  'Humanize',
  'Legato',
  'Reverse',
  'To the scale',
  'Invert',
  'Flam',
  'Glue',
  'Stretch',
  'Arpeggiate',
  'Strum',
  'Chop',
  'Chord',
  'Add a lane',
  'Drum kit',
];

beforeEach(() => {
  resetEditorForTest();
});

afterEach(() => {
  cleanup();
  delete document.documentElement.dataset.theme;
});

describe('⛔ TASK-437G: every editor control a small icon', () => {
  it('carries every control, each named, each with its tooltip', () => {
    open();
    render(<Editor />);
    const bar = screen.getByRole('toolbar');
    for (const name of NAMES) {
      const control = bar.querySelector(`[aria-label="${name}"]`);
      expect(control, `${name} is missing from the toolbar`).not.toBeNull();
      expect(control?.getAttribute('data-tip'), `${name} has no tooltip`).toContain(name);
    }
    // ⚠ The transforms with a shortcut say it in their tooltip.
    expect(bar.querySelector('[aria-label="Quantize"]')?.getAttribute('data-tip-key')).toBe(
      'Ctrl+U',
    );
  });

  it('⛔ leaves no long key in the editor', () => {
    open();
    render(<Editor />);
    expect(document.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
  });

  it('the switches are icon toggles: aria-pressed, an LED pip each', () => {
    open();
    render(<Editor />);
    for (const id of [
      'roll-loop',
      'roll-scale-lock',
      'roll-fold',
      'roll-velocity',
      'roll-chance',
    ]) {
      const toggle = screen.getByTestId(id);
      expect(toggle.getAttribute('aria-pressed'), id).toMatch(/true|false/);
      expect(toggle.querySelector('.wavelyne-kit-pip'), id).not.toBeNull();
    }
  });

  it.each(['dark', 'light'] as const)('⛔ axe finds nothing — %s theme', async (theme) => {
    document.documentElement.dataset.theme = theme;
    open();
    render(<Editor />);
    expect(await violations(screen.getByRole('toolbar'))).toEqual([]);
  });
});
