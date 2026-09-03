/**
 * Settings → Audio — the output device, and how much of it Ronin takes.
 *
 * ⛔⛔ **THIS PANEL DID NOT EXIST, AND THAT IS WHY TASK-097B STAYED
 * UNTICKED.** `{ id: 'audio', labelKey: 'settings.audio' }` was a tab with no
 * `Panel`, so it drew an empty body — and `device::enumerate`,
 * `device::resolve`, `device::negotiate`, `Granted` and `ModeReason` had **no
 * caller anywhere outside `device.rs`**. The engine opened
 * `default_output_device()` regardless. A producer with an interface and onboard
 * sound got whichever one Windows preferred, with nowhere to say otherwise.
 *
 * ⚠ **The ninth instance of this project's signature defect**, and the roadmap
 * caught it before it shipped rather than after.
 *
 * ⛔ **THE MODE IS SHOWN WITH ITS REASON, AND THAT IS NOT DECORATION.** The
 * trade — latency against sharing the device with everything else on the machine
 * — is the producer's to make. A screen that showed only *"Exclusive"* would
 * have given them the answer without the question, and the first they would know
 * about their browser going silent is when it did.
 *
 * ⚠ **Choosing a device REOPENS the stream**, because that is what a producer
 * means by choosing an output. A setting that took effect at the next launch
 * would be a setting they tried twice and then gave up on.
 */

import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { AudioDevices } from '../../bindings/AudioDevices';
import { callBackend } from '../../lib/backend';

/** ⛔ The three rungs, in the order the ladder tries them. */
const MODES = ['lowLatencyShared', 'exclusive', 'shared'] as const;

/**
 * How a device's smallest period reads.
 *
 * ⚠ **`null` is "the driver would not say", never a number.** A device that has
 * not been asked must not be drawn as one that offered 2.7 ms — see
 * `DeviceInfo::min_period_frames`, which makes the same point from the engine's
 * side.
 */
function period(frames: number | null, rate: number): string | null {
  if (frames === null || rate <= 0) return null;
  return `${((frames / rate) * 1000).toFixed(1)} ms`;
}

/**
 * ⛔ **What the panel draws when there is nothing to ask.**
 *
 * ⚠ No devices, no failures, nothing running, and the polite default mode — see
 * `ronin_app::audio::AudioSettings`, which says the same thing from the other
 * side. The controls still render, because a panel that renders nothing is
 * indistinguishable from one that is broken.
 */
const EMPTY: AudioDevices = {
  outputs: [],
  inputs: [],
  failures: [],
  running: null,
  settings: { device: null, mode: 'lowLatencyShared' },
  granted: null,
};

export function AudioSection() {
  const { t } = useTranslation();
  const [state, setState] = useState<AudioDevices | undefined>(undefined);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    void callBackend<AudioDevices>('audio_devices').then((answer) => {
      // ⛔⛔ **NO BACKEND IS AN ANSWER, NOT A WAIT.** `callBackend` resolves to
      // `undefined` when there is no Tauri underneath — in a browser, in an e2e
      // run, or while the seam is down — and the first draft of this panel left
      // `state` undefined and rendered *"Reading the audio devices…"* for ever.
      // ⚠ A spinner that never resolves is the one failure that looks like a
      // hang, and a producer's next move is to force-quit.
      setState(answer ?? EMPTY);
    });
  }, []);

  useEffect(refresh, [refresh]);

  const choose = useCallback(
    (device: string | null, mode: string) => {
      setBusy(true);
      void callBackend('audio_set_device', { device, mode }).then(() => {
        // ⚠ **Re-read after the reopen**, because what was granted may not be
        // what was asked: a driver too slow for the low-latency rung falls back,
        // and the panel has to say so rather than showing the request.
        setBusy(false);
        refresh();
      });
    },
    [refresh],
  );

  // ⚠ **Only the very first frame**, before the answer arrives. It cannot
  // stick: every path through `refresh` sets state — see the note there.
  if (!state) {
    return (
      <div className="ronin-settings-group">
        <p className="ronin-field-description">{t('audio.reading')}</p>
      </div>
    );
  }

  const rate =
    state.outputs.find((device) => device.name === state.running)?.sampleRates[0] ?? 48000;

  return (
    <div className="ronin-settings-group">
      <div className="ronin-field-row">
        <span className="ronin-field-text">
          <label className="ronin-field-label" htmlFor="audio-device">
            {t('audio.output')}
          </label>
          <span className="ronin-field-description">{t('audio.outputDescription')}</span>
        </span>
        <select
          id="audio-device"
          value={state.settings.device ?? ''}
          disabled={busy}
          data-testid="audio-device"
          onChange={(event) => {
            const raw = event.target.value;
            choose(raw === '' ? null : raw, state.settings.mode);
          }}
        >
          {/* ⚠ Always offered, so a producer can go back to letting the system
              decide. A picker you cannot back out of is a trap. */}
          <option value="">{t('audio.systemDefault')}</option>
          {state.outputs.map((device) => (
            <option key={device.id} value={device.name}>
              {device.name}
            </option>
          ))}
        </select>
      </div>

      <div className="ronin-field-row">
        <span className="ronin-field-text">
          <label className="ronin-field-label" htmlFor="audio-mode">
            {t('audio.mode')}
          </label>
          <span className="ronin-field-description">{t('audio.modeDescription')}</span>
        </span>
        <select
          id="audio-mode"
          value={state.settings.mode}
          disabled={busy}
          data-testid="audio-mode"
          onChange={(event) => {
            choose(state.settings.device ?? null, event.target.value);
          }}
        >
          {MODES.map((mode) => (
            <option key={mode} value={mode}>
              {t(`audio.modes.${mode}`)}
            </option>
          ))}
        </select>
      </div>

      {/* ⛔ **What was actually GRANTED, and why.** Not what was asked for —
          see the file header. */}
      {state.granted && (
        <p className="ronin-field-description" data-testid="audio-granted">
          {t(`audio.granted.${state.granted.mode}`)}
          {' — '}
          {t(`audio.reasons.${state.granted.reason}`)}
        </p>
      )}

      {/* ⚠ **The device that is OPEN, which is not always the one chosen.** A
          producer who unplugged their interface gets the default and has to be
          told, rather than seeing their choice still lit. */}
      {state.running && (
        <p className="ronin-field-description" data-testid="audio-running">
          {t('audio.running', { device: state.running })}
          {(() => {
            const smallest = state.outputs.find((device) => device.name === state.running);
            const shown = smallest ? period(smallest.minPeriodFrames, rate) : null;
            return shown === null ? '' : ` · ${t('audio.smallestPeriod', { period: shown })}`;
          })()}
        </p>
      )}

      {/* ⛔ **A host that refused to answer says so.** An empty list with a
          failure is a broken machine; an empty list with none is a machine with
          no sound card, and drawing the two the same way would tell somebody
          with a driver problem that they have no hardware. */}
      {state.failures.length > 0 && (
        <p className="ronin-field-description" data-testid="audio-failures">
          {t('audio.hostFailed', {
            hosts: state.failures.map((failure) => failure.host).join(', '),
          })}
        </p>
      )}
    </div>
  );
}
