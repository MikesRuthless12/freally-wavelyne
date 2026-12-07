/**
 * Settings → Audio — the output device, and how much of it Wavelyne takes.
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
import { stageSetting, useDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { Selector } from '../controls/Selector';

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
 * `wavelyne_app::audio::AudioSettings`, which says the same thing from the other
 * side. The controls still render, because a panel that renders nothing is
 * indistinguishable from one that is broken.
 */
const EMPTY: AudioDevices = {
  outputs: [],
  inputs: [],
  failures: [],
  running: null,
  settings: { device: null, mode: 'lowLatencyShared' },
  // ⚠ Nothing is open, so there is no measurement — only the advertised figure.
  grantedPeriodFrames: null,
  granted: null,
  // ⚠ The rate a fresh session opens at, so the millisecond figure has a
  // divisor even before a device answers.
  sampleRate: 48000,
};

export function AudioSection() {
  const { t } = useTranslation();
  const [state, setState] = useState<AudioDevices | undefined>(undefined);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    // ⛔ **`catch` as well as `then`.** A rejected call left `state` unset and
    // the panel rendered "Reading the audio devices…" for ever — the same
    // never-resolving spinner the `?? EMPTY` below was added to prevent,
    // reached by the other door. ⚠ Found by `/code-review`.
    void callBackend<AudioDevices>('audio_devices')
      .catch(() => undefined)
      .then((answer) => {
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

  /**
   * ⛔⛔ **Staged: the device opens on Apply, never on a pick** (the owner, 2026-11-17: Settings
   * saves nothing until Apply or OK). A pick shows on the pickers; Apply reopens the stream once,
   * with the device and the mode together; Cancel opens nothing.
   */
  const choose = useCallback(
    (device: string | null, mode: string) => {
      stageSetting(
        'audio',
        'audio.output',
        { device, mode },
        {
          live: state?.settings ?? EMPTY.settings,
          commit: () => {
            setBusy(true);
            // ⛔ **`finally`, not `then`.** `audio_set_device` rejects when the
            // settings document cannot be written — a read-only or full config folder
            // — and clearing `busy` only in `then` left both pickers permanently
            // disabled with no message. ⚠ Found by `/code-review`.
            return callBackend('audio_set_device', { device, mode }).finally(() => {
              // ⚠ **Re-read after the reopen**, because what was granted may not be
              // what was asked: a driver too slow for the low-latency rung falls back,
              // and the panel has to say so rather than showing the request.
              setBusy(false);
              refresh();
            });
          },
        },
      );
    },
    [refresh, state],
  );
  const chosen = useDraft<{ device: string | null; mode: string }>(
    'audio.output',
    state?.settings ?? EMPTY.settings,
  );
  // ⚠ The system's device, in the polite default mode (`wavelyne_app::audio::AudioSettings`).
  useRestoreDefaults('audio', [], () => {
    choose(null, EMPTY.settings.mode);
  });

  // ⚠ **Only the very first frame**, before the answer arrives. It cannot
  // stick: every path through `refresh` sets state — see the note there.
  if (!state) {
    return (
      <div className="wavelyne-settings-group">
        <p className="wavelyne-field-description">{t('audio.reading')}</p>
      </div>
    );
  }

  // ⚠ **Looked up once.** It was found here and again inside the "running" line
  // below — a small thing, and `/simplify` was right that one lookup reads
  // better than two that can drift.
  const open = state.outputs.find((device) => device.name === state.running);
  // ⛔ **The rate the STREAM opened at, not the device's first advertised one.**
  // The backend computes `granted` against the session rate; computing the
  // millisecond figure against `sampleRates[0]` put two numbers about the same
  // device on screen that could not both be right — 2.9 ms beside a decision
  // made at 48 kHz. ⚠ Found by `/code-review`.
  const rate = state.sampleRate;
  // ⛔⛔ **THE MEASURED PERIOD WINS OVER THE ADVERTISED ONE.**
  //
  // ▶ **`minPeriodFrames` is what the driver CLAIMS it can do**; when a
  // low-latency stream is open, `grantedPeriodFrames` is what
  // `InitializeSharedAudioStream` actually took. ⚠ On the development machine
  // the driver advertises 480 and the stream runs at 480, so they agree — but a
  // panel that showed the claim beside a running stream would be the project's
  // own *“a declared number is not a measurement”* rule broken on the one screen
  // this task exists to make honest. ⚠ For a device that is not open the
  // advertised figure is all there is, and it is a prediction.
  const measured = open ? state.grantedPeriodFrames : null;
  const frames = measured ?? (open ? open.minPeriodFrames : null);
  const shown = frames === null ? null : period(frames, rate);
  // ⛔⛔ **THE LABEL HAS TO MOVE WITH THE NUMBER.**
  //
  // ⚠ **Making the number honest and leaving the label was a defect of its
  // own** — `audio.smallestPeriod` reads *"smallest period 10.0 ms"* on a device
  // whose smallest advertised period is 2.7 ms. ▶ A measured period is not the
  // smallest anything; it is what the stream is running at. Found by
  // `/code-review`.
  const periodLabel = measured === null ? 'audio.smallestPeriod' : 'audio.runningPeriod';

  return (
    <div className="wavelyne-settings-group">
      {/* ⛔ **`Selector`, not a hand-rolled `<select>`.** The first draft typed
          the markup out twice and neither picker carried `className="wavelyne-select"`
          — so both skipped the `.wavelyne-select` rules (hit target, border, radius,
          surface, disabled opacity) and did not match the theme picker one panel
          over. ⚠ A visual defect found by `/simplify`'s reuse pass. */}
      <Selector
        label={t('audio.output')}
        description={t('audio.outputDescription')}
        value={chosen.device ?? ''}
        disabled={busy}
        testId="audio-device"
        options={[
          // ⚠ Always offered, so a producer can go back to letting the system
          // decide. A picker you cannot back out of is a trap.
          { value: '', label: t('audio.systemDefault') },
          ...state.outputs.map((device) => ({ value: device.name, label: device.name })),
        ]}
        onChange={(picked) => {
          choose(picked === '' ? null : picked, chosen.mode);
        }}
      />

      <Selector
        label={t('audio.mode')}
        description={t('audio.modeDescription')}
        value={chosen.mode}
        disabled={busy}
        testId="audio-mode"
        options={MODES.map((mode) => ({ value: mode, label: t(`audio.modes.${mode}`) }))}
        onChange={(picked) => {
          choose(chosen.device, picked);
        }}
      />

      {/* ⛔ **What was actually GRANTED, and why.** Not what was asked for —
          see the file header. */}
      {state.granted && (
        <p className="wavelyne-field-description" data-testid="audio-granted">
          {t(`audio.granted.${state.granted.mode}`)}
          {' — '}
          {t(`audio.reasons.${state.granted.reason}`)}
        </p>
      )}

      {/* ⚠ **The device that is OPEN, which is not always the one chosen.** A
          producer who unplugged their interface gets the default and has to be
          told, rather than seeing their choice still lit. */}
      {state.running && (
        <p className="wavelyne-field-description" data-testid="audio-running">
          {t('audio.running', { device: state.running })}
          {shown === null ? '' : ` · ${t(periodLabel, { period: shown })}`}
        </p>
      )}

      {/* ⛔ **A host that refused to answer says so.** An empty list with a
          failure is a broken machine; an empty list with none is a machine with
          no sound card, and drawing the two the same way would tell somebody
          with a driver problem that they have no hardware. */}
      {state.failures.length > 0 && (
        <p className="wavelyne-field-description" data-testid="audio-failures">
          {t('audio.hostFailed', {
            hosts: state.failures.map((failure) => failure.host).join(', '),
          })}
        </p>
      )}
    </div>
  );
}
