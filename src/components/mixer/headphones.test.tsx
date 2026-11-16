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
 * - **nothing is asked of the network until the producer allows it**: a pick
 *   the backend answers `downloadsOff` puts the question, in words that say
 *   what is fetched, and only *Allow and download* asks again;
 * - a file of their own never asks the question;
 * - a refusal is said in a sentence, with its line.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { HeadphoneAnswer } from '../../bindings/HeadphoneAnswer';
import type { HeadphoneView } from '../../bindings/HeadphoneView';
import { resetHeadphonesForTest, useHeadphones } from '../../state/headphones';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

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

// ⚠ Made-up names: the list the backend answers is the backend's.
const MODELS = [
  'Acme Closed 100',
  'Acme Open 200',
  'Brand X Studio',
  'Brand X Studio (worn earpads)',
];

const NOTHING: HeadphoneView = {
  on: false,
  linearPhase: false,
  name: null,
  fromFile: false,
  worstDb: null,
  bands: 0,
  hasCurve: false,
  downloads: false,
};

const PLAYING: HeadphoneView = {
  ...NOTHING,
  on: true,
  name: 'Brand X Studio',
  bands: 10,
  hasCurve: true,
  downloads: true,
};

/** A backend that holds `view`, and answers each command as the shell does. */
function backend(
  start: HeadphoneView,
  pick?: (model: string, view: HeadphoneView) => HeadphoneAnswer,
) {
  let view = start;
  callBackend.mockImplementation((command: string, args?: Record<string, unknown>) => {
    switch (command) {
      case 'headphones_state':
        return Promise.resolve(view);
      case 'headphones_models':
        return Promise.resolve(MODELS);
      case 'headphones_set_on':
        view = { ...view, on: args?.on === true && view.hasCurve };
        return Promise.resolve(view);
      case 'headphones_set_phase':
        view = { ...view, linearPhase: args?.linearPhase === true };
        return Promise.resolve(view);
      case 'headphones_allow_downloads':
        view = { ...view, downloads: args?.allow === true };
        return Promise.resolve(view);
      case 'headphones_pick': {
        const answer = pick?.(String(args?.model), view) ?? { outcome: 'unreachable' as const };
        if (answer.outcome === 'set') view = answer.view;
        return Promise.resolve(answer);
      }
      default:
        return Promise.resolve(undefined);
    }
  });
}

/** The shell's own rule: no fetch while downloads are off. */
const fetched = (model: string, view: HeadphoneView): HeadphoneAnswer =>
  view.downloads
    ? { outcome: 'set', view: { ...view, on: true, name: model, bands: 10, hasCurve: true } }
    : { outcome: 'downloadsOff' };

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
  async function dialog(start: HeadphoneView, pick = fetched) {
    backend(start, pick);
    await open();
    fireEvent.click(screen.getByTestId('headphones-choose'));
    await screen.findByTestId('headphones-dialog');
    await waitFor(() => {
      expect(screen.getAllByRole('option')).toHaveLength(MODELS.length);
    });
  }

  it('lists the models the backend names, and finds one by any of its words', async () => {
    await dialog(NOTHING);
    expect(screen.getAllByRole('option').map((row) => row.textContent)).toEqual(MODELS);
    fireEvent.change(screen.getByTestId('headphones-search'), { target: { value: 'studio x' } });
    expect(screen.getAllByRole('option').map((row) => row.textContent)).toEqual([
      'Brand X Studio',
      'Brand X Studio (worn earpads)',
    ]);
    fireEvent.change(screen.getByTestId('headphones-search'), {
      target: { value: 'nothing like it' },
    });
    expect(screen.queryByRole('option')).toBeNull();
    expect(screen.getByTestId('headphones-no-match')).toHaveTextContent(/curve file of your own/i);
    // Nothing is picked yet, so there is nothing to use.
    expect(screen.getByTestId('headphones-use')).toBeDisabled();
  });

  it('⛔⛔ asks before the first download: the question is put only when the backend refuses, and only Allow asks again', async () => {
    await dialog(NOTHING);
    expect(screen.queryByTestId('headphones-consent')).toBeNull();
    fireEvent.click(screen.getByText('Acme Open 200'));
    fireEvent.click(screen.getByTestId('headphones-use'));
    // ⛔ The pick went to the backend, which said downloads are off: nothing fetched.
    const consent = await screen.findByTestId('headphones-consent');
    expect(called('headphones_pick')).toHaveLength(1);
    expect(called('headphones_allow_downloads')).toHaveLength(0);
    // ⛔ The words say what is fetched, from where, and that nothing about them is sent.
    expect(consent).toHaveTextContent(/one small text file/i);
    expect(consent).toHaveTextContent(/AutoEq/);
    expect(consent).toHaveTextContent(/nothing about you/i);
    expect(screen.getByTestId('headphones-key')).toHaveAttribute('aria-pressed', 'false');

    fireEvent.click(screen.getByTestId('headphones-allow'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_allow_downloads', { allow: true });
    });
    // ⛔ Allowed FIRST, then the same model asked for again.
    await waitFor(() => {
      expect(called('headphones_pick')).toHaveLength(2);
    });
    const order = callBackend.mock.calls.map(([name]) => name);
    expect(order.lastIndexOf('headphones_allow_downloads')).toBeLessThan(
      order.lastIndexOf('headphones_pick'),
    );
    expect(called('headphones_pick')[1]?.[1]).toEqual({ model: 'Acme Open 200' });
    // The curve is in: the key is lit, the question is gone, and the choice is remembered.
    await waitFor(() => {
      expect(screen.getByTestId('headphones-key')).toHaveAttribute('aria-pressed', 'true');
    });
    expect(screen.queryByTestId('headphones-consent')).toBeNull();
    expect(screen.getByTestId('headphones-playing')).toHaveTextContent('Acme Open 200 · 10 bands');
    expect(screen.getByTestId('headphones-downloads')).toBeChecked();
    expect(usePreferences.getState().headphoneDownloads).toBe(true);
  });

  it('⛔ once allowed, a pick is one command and no question; unticking the box stops it again', async () => {
    await dialog({ ...NOTHING, downloads: true });
    fireEvent.click(screen.getByText('Brand X Studio'));
    fireEvent.click(screen.getByTestId('headphones-use'));
    await waitFor(() => {
      expect(screen.getByTestId('headphones-playing')).toHaveTextContent(
        'Brand X Studio · 10 bands',
      );
    });
    expect(screen.queryByTestId('headphones-consent')).toBeNull();
    expect(called('headphones_allow_downloads')).toHaveLength(0);
    fireEvent.click(screen.getByTestId('headphones-downloads'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_allow_downloads', { allow: false });
    });
    await waitFor(() => {
      expect(screen.getByTestId('headphones-downloads')).not.toBeChecked();
    });
  });

  it('works the list from the keyboard: arrows move the choice, Enter uses it', async () => {
    await dialog({ ...NOTHING, downloads: true });
    const list = screen.getByTestId('headphones-models');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent('Acme Open 200');
    fireEvent.keyDown(list, { key: 'End' });
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent(
      'Brand X Studio (worn earpads)',
    );
    fireEvent.keyDown(list, { key: 'Home' });
    fireEvent.keyDown(list, { key: 'Enter' });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('headphones_pick', { model: 'Acme Closed 100' });
    });
  });

  it('⛔ a curve file of their own never asks the question, and a refusal is said with its line', async () => {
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
    expect(screen.queryByTestId('headphones-consent')).toBeNull();
    expect(called('headphones_pick')).toHaveLength(0);
    expect(called('headphones_allow_downloads')).toHaveLength(0);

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

  it('says so when a curve could not be downloaded, and keeps what was playing', async () => {
    await dialog(PLAYING, () => ({ outcome: 'unreachable' }));
    fireEvent.click(screen.getByText('Acme Closed 100'));
    fireEvent.click(screen.getByTestId('headphones-use'));
    await waitFor(() => {
      expect(screen.getByTestId('headphones-problem')).toHaveTextContent(
        /could not be downloaded/i,
      );
    });
    expect(screen.getByTestId('headphones-playing')).toHaveTextContent('Brand X Studio · 10 bands');
    expect(screen.getByTestId('headphones-key')).toHaveAttribute('aria-pressed', 'true');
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
