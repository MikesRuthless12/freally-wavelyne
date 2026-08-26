/**
 * The transport, and the strip controls that feed it.
 *
 * ⛔ **These exist because Phase 2 shipped an engine nothing called.** Every
 * piece of recording was built, unit-tested and green, and the production
 * application had no path to any of it — the tests covered the pieces and never
 * the seam. So the claim under test here is not "does the button render" but
 * **"does pressing it reach the command it says it reaches"**. A test that
 * mounts a control without asserting the call would repeat the original defect
 * exactly.
 *
 * ⛔ **The ordering test is the important one.** `record_start` opens the file
 * and can fail; `transport_record` rolls. Rolling first means a performance
 * happens with nowhere to put it, and the failure is unrecoverable because the
 * performance already happened.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { AudioStatus } from '../../bindings/AudioStatus';
import { useAudioStatus } from '../../state/audio';
import { resetTransportForTest } from '../../state/transport';

import { TransportBar } from './TransportBar';

// ⛔ **One ordered log across BOTH doors.** `record_start` goes through
// `callBackendResult` and `transport_record` through `callBackend`, so reading
// the two mocks' call lists and concatenating them reports the order they were
// DECLARED in, not the order they happened. The first version of this file did
// exactly that and its ordering test measured the harness.
const { calls, callBackend, callBackendResult, hasBackend } = vi.hoisted(() => {
  const calls: string[] = [];
  return {
    calls,
    callBackend: vi.fn((command: string, _args?: Record<string, unknown>) => {
      calls.push(command);
      return Promise.resolve(undefined as unknown);
    }),
    callBackendResult: vi.fn((command: string, _args?: Record<string, unknown>) => {
      calls.push(command);
      return Promise.resolve({ value: 'C:/Takes/take-1-0000.wav' } as {
        value?: unknown;
        error?: string;
      });
    }),
    hasBackend: vi.fn(() => true),
  };
});

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend }));

function status(overrides: Partial<AudioStatus> = {}): AudioStatus {
  return {
    running: true,
    failure: null,
    device: 'Scarlett 2i2',
    sampleRate: 48_000,
    position: 0n,
    xruns: 0,
    stopped: false,
    inputChannels: 2,
    transport: 'stopped',
    ...overrides,
  };
}

function seed(overrides: Partial<AudioStatus> = {}): void {
  act(() => {
    useAudioStatus.setState({ status: status(overrides) });
  });
}

/** Which commands were posted, in the order they actually happened. */
function posted(): string[] {
  return [...calls];
}

beforeEach(() => {
  calls.length = 0;
  callBackend.mockClear();
  callBackend.mockImplementation((command: string) => {
    calls.push(command);
    return Promise.resolve(undefined as unknown);
  });
  callBackendResult.mockClear();
  callBackendResult.mockImplementation((command: string) => {
    calls.push(command);
    return Promise.resolve({ value: 'C:/Takes/take-1-0000.wav' });
  });
});

afterEach(() => {
  act(() => {
    resetTransportForTest();
    useAudioStatus.setState({ status: null });
  });
});

describe('the transport', () => {
  it('rolls when Play is pressed', () => {
    render(<TransportBar />);
    seed();
    fireEvent.click(screen.getByTestId('transport-play'));
    expect(posted()).toContain('transport_play');
  });

  it('opens the take BEFORE it rolls', async () => {
    // ⛔ The order is the whole point. `record_start` can fail — an unwritable
    // folder, a full disk — and a transport that had already rolled would mean
    // a performance with nowhere to go.
    render(<TransportBar />);
    seed();
    fireEvent.click(screen.getByTestId('transport-record'));
    // ⚠ The second command is posted after the first RESOLVES, so this has to
    // wait for it rather than assert on the same tick.
    await waitFor(() => {
      expect(posted()).toContain('transport_record');
    });
    const order = posted();
    const opened = order.indexOf('record_start');
    const rolled = order.indexOf('transport_record');
    expect(opened, 'the take was never opened').toBeGreaterThanOrEqual(0);
    expect(rolled, 'the transport never rolled').toBeGreaterThanOrEqual(0);
    expect(opened, 'the transport rolled before the file was opened').toBeLessThan(rolled);
  });

  it('does not roll at all when the take cannot be opened, and says why', async () => {
    // ⛔ A Record button that silently does nothing is how a producer discovers
    // at the end of a session that the folder was read-only.
    callBackendResult.mockImplementation((command: string) => {
      calls.push(command);
      return Promise.resolve({ error: 'no writable takes folder' });
    });
    render(<TransportBar />);
    seed();
    fireEvent.click(screen.getByTestId('transport-record'));
    await waitFor(() => {
      expect(screen.getByTestId('transport-error')).toHaveTextContent(/no writable takes folder/i);
    });
    // ⛔ Asserted AFTER the error has rendered, so this is not merely racing
    // the command it is claiming never happened.
    expect(posted()).not.toContain('transport_record');
  });

  it('stops the transport before it closes the take', async () => {
    // ⚠ Closing the file while the engine is still filling the ring means the
    // writer is chasing a producer that has not stopped producing.
    render(<TransportBar />);
    seed({ transport: 'recording' });
    fireEvent.click(screen.getByTestId('transport-stop'));
    await waitFor(() => {
      expect(posted()).toContain('record_stop');
    });
    const order = posted();
    expect(order.indexOf('transport_stop')).toBeLessThan(order.indexOf('record_stop'));
  });

  it('draws the state the ENGINE published, not the button that was pressed', () => {
    // ⛔ Build Philosophy §5. A count-in is its own state: the metronome clicks
    // and the recorder does not write, and a transport claiming "recording"
    // through the count would have a producer believe the first bar was caught.
    render(<TransportBar />);
    seed({ transport: 'countingIn' });
    expect(screen.getByTestId('transport-state')).toHaveTextContent(/counting/i);
    expect(screen.getByTestId('transport-record')).toHaveAttribute('aria-pressed', 'true');
  });

  it('will not roll when no device is open', () => {
    // ⚠ A playhead moving with nothing to render is a lie about what is
    // happening. Disabled and visible, never hidden.
    render(<TransportBar />);
    seed({ running: false, device: null });
    expect(screen.getByTestId('transport-play')).toBeDisabled();
    expect(screen.getByTestId('transport-record')).toBeDisabled();
  });
});
