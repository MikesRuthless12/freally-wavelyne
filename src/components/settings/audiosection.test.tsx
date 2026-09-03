/**
 * ⛔⛔ **SETTINGS ▸ AUDIO EXISTS, AND IT NAMES WHAT WAS GRANTED.**
 *
 * TASK-097B. ▶ **The panel that did not exist**, which is why the roadmap
 * refused to tick this task. `{ id: 'audio', labelKey: 'settings.audio' }` was a
 * tab with no `Panel`, so selecting it drew an empty body — and
 * `device::enumerate`, `device::resolve`, `device::negotiate`, `Granted` and
 * `ModeReason` had **no caller anywhere outside `device.rs`**. The engine opened
 * `default_output_device()` regardless.
 *
 * ⚠ **The ninth instance of this project's signature defect**, caught before it
 * shipped.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { AudioDevices } from '../../bindings/AudioDevices';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn(),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  hasBackend: () => true,
}));

const { AudioSection } = await import('./AudioSection');

/** One output, as `device::enumerate` describes one. */
function output(name: string, extra: Record<string, unknown> = {}) {
  return {
    id: `WASAPI:output:${name}#0`,
    name,
    host: 'WASAPI',
    minPeriodFrames: 128,
    direction: 'Output',
    isDefault: name === 'Speakers',
    channels: 2,
    sampleRates: [48000],
    bufferFrames: [128, 2048],
    ...extra,
  };
}

function answer(extra: Partial<AudioDevices> = {}): AudioDevices {
  return {
    outputs: [output('Speakers'), output('Focusrite USB')],
    inputs: [],
    failures: [],
    running: 'Speakers',
    sampleRate: 48000,
    settings: { device: null, mode: 'lowLatencyShared' },
    granted: {
      mode: 'lowLatencyShared',
      reason: 'lowLatencyOffered',
      sharesTheDevice: true,
    },
    ...extra,
  } as AudioDevices;
}

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'audio_devices' ? answer() : undefined),
  );
});

describe('Settings ▸ Audio', () => {
  it('lists every output this machine has', async () => {
    render(<AudioSection />);
    const picker = await screen.findByTestId<HTMLSelectElement>('audio-device');
    const offered = Array.from(picker.options).map((option) => option.textContent);
    expect(offered).toContain('Speakers');
    expect(offered).toContain('Focusrite USB');
  });

  /**
   * ⛔⛔ **THE ASSERTION THIS FILE EXISTS FOR.**
   *
   * ▶ The panel must say **which rung was granted and why**. The trade — latency
   * against sharing the device with everything else on the machine — is the
   * producer's to make, and a screen showing only the mode has given them the
   * answer without the question.
   */
  it('names the mode that was granted, and the reason', async () => {
    render(<AudioSection />);
    const granted = await screen.findByTestId('audio-granted');
    expect(granted.textContent).toContain('Low latency, shared');
    expect(granted.textContent).toContain('the driver offers a small enough period');
  });

  /**
   * ⛔ **A fallback is SHOWN, not hidden.**
   *
   * ⚠ A producer who asked for low latency and got ordinary shared, because
   * their driver is too slow, must be told — otherwise they are debugging a
   * latency figure that was never going to happen.
   */
  it('says so when the ladder fell back', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              granted: {
                mode: 'shared',
                reason: 'lowLatencyTooSlow',
                sharesTheDevice: true,
              },
            })
          : undefined,
      ),
    );
    render(<AudioSection />);
    const granted = await screen.findByTestId('audio-granted');
    expect(granted.textContent).toContain('too slow for low latency');
  });

  it('chooses a device, and re-reads what was granted', async () => {
    render(<AudioSection />);
    const picker = await screen.findByTestId('audio-device');
    fireEvent.change(picker, { target: { value: 'Focusrite USB' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('audio_set_device', {
        device: 'Focusrite USB',
        mode: 'lowLatencyShared',
      });
    });
    // ⛔ **Re-read after the change**, because what was granted may not be what
    // was asked.
    expect(callBackend.mock.calls.filter(([command]) => command === 'audio_devices')).toHaveLength(
      2,
    );
  });

  /** ⚠ A picker you cannot back out of is a trap. */
  it('lets the producer go back to the system default', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              settings: { device: 'Focusrite USB', mode: 'exclusive' },
            })
          : undefined,
      ),
    );
    render(<AudioSection />);
    const picker = await screen.findByTestId<HTMLSelectElement>('audio-device');
    expect(picker.value).toBe('Focusrite USB');
    fireEvent.change(picker, { target: { value: '' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('audio_set_device', {
        device: null,
        mode: 'exclusive',
      });
    });
  });

  it('changes how much of the device to take', async () => {
    render(<AudioSection />);
    const modes = await screen.findByTestId('audio-mode');
    fireEvent.change(modes, { target: { value: 'exclusive' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('audio_set_device', {
        device: null,
        mode: 'exclusive',
      });
    });
  });

  /**
   * ⛔ **A HOST THAT REFUSED TO ANSWER IS NOT A MACHINE WITH NO SOUND CARD.**
   *
   * ⚠ Drawing the two the same way would tell a producer with a driver problem
   * that they have no hardware, which sends them to the wrong shop.
   */
  it('says which audio system did not answer', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              outputs: [],
              failures: [{ host: 'ASIO', reason: 'no driver' }],
            })
          : undefined,
      ),
    );
    render(<AudioSection />);
    const failures = await screen.findByTestId('audio-failures');
    expect(failures.textContent).toContain('ASIO');
  });

  /**
   * ⛔ **The device that is OPEN, not the one that was asked for.**
   *
   * ⚠ A producer who unplugged their interface gets the default, and has to be
   * told — rather than seeing their choice still lit while something else plays.
   */
  it('names the device that is actually playing', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              running: 'Speakers',
              settings: { device: 'Focusrite USB', mode: 'lowLatencyShared' },
            })
          : undefined,
      ),
    );
    render(<AudioSection />);
    const running = await screen.findByTestId('audio-running');
    expect(running.textContent).toContain('Speakers');
  });
});
