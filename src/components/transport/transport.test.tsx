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
    position: 0,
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

  it('⛔ opens the take and rolls in ONE command, with no round trip between', async () => {
    // ⛔ **Owner's requirement, 2026-08-26:** recording has to start on the
    // press. It used to be two commands with a JavaScript `await` between
    // them — `record_start`, then `transport_record` — and that IPC round trip
    // is the gap a producer was hearing at the front of every take.
    //
    // ⚠ **The ordering guarantee did not disappear with the second command; it
    // moved into Rust**, where `src-tauri/tests/record_opens_before_it_rolls.rs`
    // asserts it over the source. The file is still opened before the transport
    // rolls, because an unwritable folder has to be "choose another folder"
    // rather than "that performance is gone".
    render(<TransportBar />);
    seed();
    fireEvent.click(screen.getByTestId('transport-record'));
    await waitFor(() => {
      expect(posted()).toContain('transport_toggle_record');
    });
    const order = posted();
    expect(order).not.toContain('record_start');
    expect(order).not.toContain('transport_record');
    // ⚠ One command for the press, not two. The count is the claim.
    expect(order.filter((command) => command === 'transport_toggle_record')).toHaveLength(1);
  });

  it('⛔ stops the take when Record is pressed a second time', async () => {
    // ⛔ Owner's requirement: "or after I press the Record button again to turn
    // it off." Rust decides which of the two the press means, from whether a
    // take is open — so there is one answer rather than a front end guessing
    // from a state that may be a second old.
    render(<TransportBar />);
    seed({ transport: 'recording' });
    fireEvent.click(screen.getByTestId('transport-record'));
    await waitFor(() => {
      expect(posted()).toContain('transport_toggle_record');
    });
  });

  it('⛔ acknowledges the press at once without claiming the engine agreed', () => {
    // ⛔ **The two claims are different and only one of them could be wrong.**
    // `data-pending` says "I heard you"; `aria-pressed` says what the ENGINE
    // published. A button that lit `aria-pressed` on click would be lying for
    // one audio block — and that block is the one being listened to.
    render(<TransportBar />);
    seed();
    fireEvent.click(screen.getByTestId('transport-play'));
    const button = screen.getByTestId('transport-play');
    expect(button).toHaveAttribute('data-pending', 'true');
    expect(button).toHaveAttribute('aria-pressed', 'false');
  });

  it('⛔ stops the transport and closes the take in ONE command', async () => {
    // ⚠ It used to be `transport_stop` and then `record_stop`, with an `await`
    // between them — a round trip of audio nobody asked to keep. The order
    // still matters and is still guaranteed: `src-tauri`'s own gate asserts
    // that `transport_stop` stops the transport before it closes the take.
    render(<TransportBar />);
    seed({ transport: 'recording' });
    fireEvent.click(screen.getByTestId('transport-stop'));
    await waitFor(() => {
      expect(posted()).toContain('transport_stop');
    });
    expect(posted()).not.toContain('record_stop');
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
