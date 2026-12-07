/**
 * The input picker (TASK-405; Handscore's PRD FR-157) against the test's mocked bridge: the
 * computer's inputs by name and a channel, each choice kept; and the one sentence the shape's
 * sidechain branch keeps (Wavelyne's own bridge never answers it).
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/InputPicker.test.tsx` at `7949472`.
 * ⚠ Its DAW case read three hosts' routing lines, which did not come (`left-out.json`): it reads
 * the one sentence M2 rewrote for Wavelyne instead.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type * as IpcModule from '../../../score/lib/ipc';
import { loadDevices, resetListen, useListen } from '../../../score/state/listen';
import { MOCK_DEVICES, mockListen, type ListenBridge } from '../../../score/test/ipc-mock-listen';
import { InputPicker } from './InputPicker';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

let bridge: ListenBridge;
const settle = () => new Promise((r) => setTimeout(r, 0));

/** The picker shown, the inputs loaded as the Listen dialog loads them. */
const picker = () =>
  act(async () => {
    render(<InputPicker />);
    await loadDevices();
    await settle();
  });

beforeEach(() => {
  bridge = mockListen();
  invoke.mockImplementation(bridge.invoke);
});
afterEach(() => {
  cleanup();
  resetListen();
  invoke.mockReset();
});

describe('the input picker', () => {
  it('draws nothing until the inputs are loaded', () => {
    const { container } = render(<InputPicker />);
    expect(container.textContent).toBe('');
  });

  it('lists the computer’s inputs, the default first, and keeps the one chosen', async () => {
    await picker();
    const device = screen.getByTestId<HTMLSelectElement>('listen-device');
    // Each a labelled field, as every selector in Wavelyne is.
    expect(screen.getByLabelText('Input')).toBe(device);
    const names = [...device.options].map((o) => o.textContent);
    expect(names).toEqual([
      `The system's default (${MOCK_DEVICES[0]?.name})`,
      ...MOCK_DEVICES.map((d) => d.name),
    ]);
    // The default device is a mono microphone: one channel, nothing to pick.
    expect(screen.getByTestId<HTMLSelectElement>('listen-channel').disabled).toBe(true);

    const line = MOCK_DEVICES[1]?.name ?? '';
    await act(async () => {
      fireEvent.change(device, { target: { value: line } });
      await settle();
    });
    expect(bridge.calls.at(-1)).toEqual({
      command: 'listen_set',
      args: { device: line, channel: null },
    });
    expect(useListen.getState().devices?.settings.device).toBe(line);
    const channel = screen.getByTestId<HTMLSelectElement>('listen-channel');
    expect(channel.disabled).toBe(false);
    expect([...channel.options].map((o) => o.textContent)).toEqual([
      'Every channel, mixed',
      'Channel 1',
      'Channel 2',
    ]);
    await act(async () => {
      fireEvent.change(channel, { target: { value: '2' } });
      await settle();
    });
    expect(bridge.calls.at(-1)?.args).toEqual({ device: line, channel: 2 });
    expect(useListen.getState().devices?.settings.channel).toBe(2);

    // Back to the system's default: every channel mixed again.
    await act(async () => {
      fireEvent.change(device, { target: { value: '' } });
      await settle();
    });
    expect(bridge.calls.at(-1)?.args).toEqual({ device: null, channel: null });
    expect(screen.getByTestId<HTMLSelectElement>('listen-device').value).toBe('');
  });

  it('inside a host (never Wavelyne’s own bridge), says the one sentence the shape keeps', async () => {
    bridge.hooks.listenSidechain(true);
    await picker();
    expect(screen.queryByTestId('listen-device')).toBeNull();
    expect(screen.getByTestId('listen-route').textContent).toBe(
      'Wavelyne listens on the input a track records from: nothing is heard until one is chosen.',
    );
  });
});
