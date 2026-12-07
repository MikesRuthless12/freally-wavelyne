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

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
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
const { applySettings, useSettingsDraft } = await import('../../state/settingsDraft');

/** One output, as `device::enumerate` describes one. */
function output(name: string, extra: Record<string, unknown> = {}) {
  return {
    id: `WASAPI:output:${name}#0`,
    name,
    host: 'WASAPI',
    minPeriodFrames: 128,
    // ⚠ **Lower case, because `Direction` is `"input" | "output"`.** The
    // fixture said `'Output'` and only ever compiled under the blanket cast on
    // `answer` — a fixture that does not match the binding is a test agreeing
    // with itself.
    direction: 'output',
    isDefault: name === 'Speakers',
    channels: 2,
    sampleRates: [48000],
    bufferFrames: [128, 2048],
    ...extra,
    // ⚠ `direction` widens to `string` through the spread, and `Partial<AudioDevices>`
    // is strict about it — so the fixture states the type it is standing in for.
  } as AudioDevices['outputs'][number];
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
      reason: 'lowLatencyOpened',
      sharesTheDevice: true,
    },
    // ⚠ **Stated, not left to the cast.** The backend always sends this field;
    // a fixture that omits it leans on `as AudioDevices` to compile and then
    // agrees with itself — which is what the note on `output()` above says.
    grantedPeriodFrames: null,
    ...extra,
  } satisfies AudioDevices;
}

beforeEach(() => {
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'audio_devices' ? answer() : undefined),
  );
});

describe('Settings ▸ Audio', () => {
  // ⛔⛔ **THE MEASURED PERIOD BEATS THE ADVERTISED ONE.**
  //
  // ▶ **`minPeriodFrames` is what the driver CLAIMS.** When a low-latency
  // stream is open, `grantedPeriodFrames` is what
  // `InitializeSharedAudioStream` actually took, and the two can differ — the
  // development machine advertises 480 against a 128-frame threshold and opens
  // anyway. ⚠ Showing the claim beside a running stream is this project's own
  // *“a declared number is not a measurement”* rule, broken on the one screen
  // TASK-097C exists to make honest.
  it('shows the period the stream is running at, not the one the driver advertises', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              // 128 frames at 48 kHz is 2.7 ms; 480 is 10.0 ms. Two numbers far
              // enough apart that no rounding can confuse them.
              outputs: [output('Speakers', { minPeriodFrames: 128 })],
              grantedPeriodFrames: 480,
            })
          : undefined,
      ),
    );
    render(<AudioSection />);

    // ⛔ **The label moves with the number.** ⚠ `smallest period 10.0 ms` on a
    // device advertising 2.7 ms would be a true figure under a false name.
    expect(await screen.findByText(/running at 10\.0 ms/)).toBeInTheDocument();
    expect(screen.queryByText(/smallest period/)).not.toBeInTheDocument();
    expect(screen.queryByText(/2\.7 ms/)).not.toBeInTheDocument();
  });

  // ⚠ **And the advertised figure is still shown when nothing is open at a
  // measured period** — for a closed device it is all there is, and it is a
  // prediction rather than a lie.
  it('falls back to the advertised period when no low-latency stream is open', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'audio_devices'
          ? answer({
              outputs: [output('Speakers', { minPeriodFrames: 128 })],
              grantedPeriodFrames: null,
            })
          : undefined,
      ),
    );
    render(<AudioSection />);

    // ⚠ A closed device has only the advertised figure, and it keeps its name.
    expect(await screen.findByText(/smallest period 2\.7 ms/)).toBeInTheDocument();
  });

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
    // ⚠ **`lowLatencyOpened`, not `lowLatencyOffered`.** The engine opens the
    // stream and reports what it got; it never compares against
    // `low_latency_threshold`, so a panel saying the driver *"offers a small
    // enough period"* would be describing a comparison nobody made.
    expect(granted.textContent).toContain('the stream opened at this period');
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
    // ⛔ Opened by Apply, never on the pick (2026-11-17: Settings saves nothing until Apply).
    await act(() => applySettings());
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
    await act(() => applySettings());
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
    await act(() => applySettings());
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
