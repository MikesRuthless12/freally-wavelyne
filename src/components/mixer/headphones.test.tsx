/**
 * ⛔⛔ **THE MASTER'S HEADPHONES KEY AND ITS DIALOG** — TASK-868.
 *
 * What the page owes the producer, each held here against a backend that
 * answers as the real one does:
 *
 * - the key says what is true: lit only while a curve is playing, with words
 *   beside it that the correction is on what is heard only;
 * - pressed with nothing chosen it opens the dialog; with a curve it is the
 *   switch;
 * - ⛔⛔ **no model is offered and nothing is downloaded** (Sonarworks' US 10,021,484 B2; the
 *   owner's *"Your own curve file only"*, 2026-12-05 night): only a curve file of the
 *   producer's own loads;
 * - a refusal is said in a sentence, with its line.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { HeadphoneView } from '../../bindings/HeadphoneView';
import { resetHeadphonesForTest, useHeadphones } from '../../state/headphones';
import { resetPreferencesForTest } from '../../state/preferences';

import { HeadphonesKey } from './HeadphonesKey';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

const NOTHING: HeadphoneView = {
  on: false,
  linearPhase: false,
  name: null,
  fromFile: false,
  worstDb: null,
  bands: 0,
  hasCurve: false,
};

const PLAYING: HeadphoneView = {
  ...NOTHING,
  on: true,
  name: 'Brand X Studio',
  bands: 10,
  hasCurve: true,
};

/** A backend that holds `view`, and answers each command as the shell does. */
function backend(start: HeadphoneView) {
  let view = start;
  callBackend.mockImplementation((command: string, args?: Record<string, unknown>) => {
    switch (command) {
      case 'headphones_state':
        return Promise.resolve(view);
      case 'headphones_set_on':
        view = { ...view, on: args?.on === true && view.hasCurve };
        return Promise.resolve(view);
      case 'headphones_set_phase':
        view = { ...view, linearPhase: args?.linearPhase === true };
        return Promise.resolve(view);
      default:
        return Promise.resolve(undefined);
    }
  });
}

const called = (command: string) => callBackend.mock.calls.filter(([name]) => name === command);

async function open() {
  render(<HeadphonesKey />);
  await waitFor(() => {
    expect(useHeadphones.getState().view).not.toBeNull();
  });
}

beforeEach(() => {
  callBackend.mockReset();
  act(() => {
    resetHeadphonesForTest();
    resetPreferencesForTest();
  });
});

afterEach(() => {
  act(() => {
    resetHeadphonesForTest();
  });
});

describe('the master’s Headphones key', () => {
  it('⛔ is off with nothing chosen, says so, and a press opens the dialog rather than switching anything', async () => {
    backend(NOTHING);
    await open();
    const key = screen.getByTestId('headphones-key');
    expect(key).toHaveAttribute('aria-pressed', 'false');
    expect(key).toHaveAccessibleName(/headphone correction/i);
    expect(screen.getByTestId('headphones-choose')).toHaveTextContent('Choose headphones…');
    expect(screen.queryByTestId('headphones-badge')).toBeNull();
    fireEvent.click(key);
    expect(await screen.findByTestId('headphones-dialog')).toBeInTheDocument();
    expect(called('headphones_set_on')).toHaveLength(0);
  });

  it('⛔ is lit while a curve plays, names it, and says in words that only what is heard is corrected', async () => {
    backend(PLAYING);
    await open();
    expect(screen.getByTestId('headphones-key')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('headphones-choose')).toHaveTextContent('Brand X Studio');
    expect(screen.getByTestId('headphones-choose')).toHaveAccessibleName(/Brand X Studio/);
    const badge = screen.getByTestId('headphones-badge');
    expect(badge).toHaveTextContent('Monitoring only');
    expect(badge).toHaveAttribute('title', expect.stringMatching(/exports/i));
  });

  it('⛔ with a curve, the key is the switch: a press is one command, and the badge goes with the light', async () => {
    backend(PLAYING);
    await open();
    fireEvent.click(screen.getByTestId('headphones-key'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_set_on', { on: false });
    });
    await waitFor(() => {
      expect(screen.getByTestId('headphones-key')).toHaveAttribute('aria-pressed', 'false');
    });
    expect(screen.queryByTestId('headphones-badge')).toBeNull();
    expect(screen.queryByTestId('headphones-dialog')).toBeNull();
    fireEvent.click(screen.getByTestId('headphones-key'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_set_on', { on: true });
    });
  });
});

describe('choosing the headphones', () => {
  async function dialog(start: HeadphoneView) {
    backend(start);
    await open();
    fireEvent.click(screen.getByTestId('headphones-choose'));
    await screen.findByTestId('headphones-dialog');
  }

  it('⛔⛔ offers no model and downloads nothing: only a curve file of your own loads (Sonarworks US 10,021,484 B2)', async () => {
    await dialog(NOTHING);
    expect(screen.queryByTestId('headphones-search')).toBeNull();
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(screen.queryByTestId('headphones-use')).toBeNull();
    expect(screen.queryByTestId('headphones-downloads')).toBeNull();
    expect(screen.getByTestId('headphones-own')).toHaveTextContent(/downloads nothing/i);
    expect(screen.getByTestId('headphones-dialog')).not.toHaveTextContent(/AutoEq/);
    expect(screen.getByTestId('headphones-file')).toBeEnabled();
    const asked = callBackend.mock.calls.map(([name]) => name);
    expect(asked).not.toContain('headphones_models');
    expect(asked).not.toContain('headphones_pick');
    expect(asked).not.toContain('headphones_allow_downloads');
  });

  it('⛔ a curve file of their own loads, and a refusal is said with its line', async () => {
    await dialog(NOTHING);
    const base = callBackend.getMockImplementation();
    callBackend.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'headphones_load'
        ? Promise.resolve({ outcome: 'refused', refusal: { why: 'outOfRange', line: 7 } })
        : (base?.(command, args) ?? Promise.resolve(undefined)),
    );
    fireEvent.click(screen.getByTestId('headphones-file'));
    await waitFor(() => {
      expect(screen.getByTestId('headphones-problem')).toHaveTextContent(/Line 7/);
    });

    // A file that loads, fitted: what is playing, and how closely.
    callBackend.mockImplementation((command: string, args?: Record<string, unknown>) =>
      command === 'headphones_load'
        ? Promise.resolve({
            outcome: 'set',
            view: {
              ...NOTHING,
              on: true,
              name: 'my-curve',
              fromFile: true,
              worstDb: 0.24,
              bands: 14,
              hasCurve: true,
            },
          })
        : (base?.(command, args) ?? Promise.resolve(undefined)),
    );
    fireEvent.click(screen.getByTestId('headphones-file'));
    await waitFor(() => {
      expect(screen.getByTestId('headphones-playing')).toHaveTextContent('my-curve · 14 bands');
    });
    expect(screen.getByTestId('headphones-fitted')).toHaveTextContent('0.2 dB');
    expect(screen.getByTestId('headphones-problem')).toBeEmptyDOMElement();
  });

  it('⛔ the phase is one command, and the dialog closes on its key and on Escape', async () => {
    await dialog(PLAYING);
    fireEvent.click(screen.getByTestId('headphones-phase-linear'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_set_phase', { linearPhase: true });
    });
    fireEvent.keyDown(screen.getByTestId('headphones-dialog'), { key: 'Escape' });
    await waitFor(() => {
      expect(screen.queryByTestId('headphones-dialog')).toBeNull();
    });
    fireEvent.click(screen.getByTestId('headphones-choose'));
    await screen.findByTestId('headphones-dialog');
    fireEvent.click(screen.getByTestId('headphones-close'));
    await waitFor(() => {
      expect(screen.queryByTestId('headphones-dialog')).toBeNull();
    });
  });
});
