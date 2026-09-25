/**
 * ⛔ **A failed INSTALL is not a failed CHECK, and the page says which.**
 *
 * ▶ `UpdatesSection` drew every `failed` phase as *"The check did not finish:
 * …"* — so a producer who pressed *Install* and watched the installer stop
 * was told their check had failed, and pressed *Check* again for an update
 * they had already found. ⚠ `failed` carries no reason of its own, so the
 * phase just before it decides: straight after `installing`, it was the
 * installer.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { useUpdates } from '../../state/updates';

import { UpdatesSection } from './UpdatesSection';

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

afterEach(() => {
  useUpdates.setState({ phase: { kind: 'idle' } });
});

describe('the Updates page, when something fails', () => {
  it('⛔ names the installer when it was the install that stopped', () => {
    useUpdates.setState({ phase: { kind: 'installing', reason: 'pressed' } });
    render(<UpdatesSection />);
    act(() => {
      useUpdates.setState({ phase: { kind: 'failed', reason: 'the disk is full' } });
    });

    const line = screen.getByTestId('updates-failed');
    expect(line.textContent, 'an install failure was reported as a failed check').toBe(
      'The installer stopped: the disk is full',
    );
  });

  it('⚠ still says the CHECK failed when it was the check', () => {
    useUpdates.setState({ phase: { kind: 'checking' } });
    render(<UpdatesSection />);
    act(() => {
      useUpdates.setState({ phase: { kind: 'failed', reason: 'no network' } });
    });

    expect(screen.getByTestId('updates-failed').textContent).toBe(
      'The check did not finish: no network',
    );
  });
});
