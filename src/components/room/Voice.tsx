/**
 * ⛔⛔ **THE MICROPHONE, AND EVERYTHING A PRODUCER CAN SEE ABOUT IT** —
 * TASK-109, FR-C06.
 *
 * ▶ `prd.md` § 2.5: ~32 kbps mono Opus, transparent for speech. ⛔ **Voice is
 * never the thing the app disables to save bandwidth**, and nothing on this
 * panel implies it should be — there is no quality selector and no *"reduce
 * voice"*.
 *
 * # ⛔⛔ FOUR THINGS ARE DRAWN, AND EACH ONE EXISTS BECAUSE ITS ABSENCE IS SILENT
 *
 * | **The button** | the affordance. Nothing else opens a microphone. |
 * | ⛔ **The named failure** | `getUserMedia` fails six distinguishable ways and *"could not start voice"* sends a producer nowhere. Same rule as FR-C09's diagnosis. |
 * | ⛔⛔ **What the engine GRANTED** | the only honest evidence about echo cancellation this product has — the canceller is inside the webview where no test can reach it. |
 * | ⛔⛔ **What the permission handler DID** | `handlerNeverRan` after an attempt is a bug in `webview.rs`, and without this line it is indistinguishable from a producer saying no. |
 *
 * ⚠ The last one is the difference between a diagnosis and a shrug. Measured on
 * 2026-09-10: before `webview.rs` existed, `getUserMedia` in the shipped binary
 * **hung for ever with no dialog and no error**.
 */

import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../lib/backend';
import { roomBudget } from '../../lib/room/voice';
import { liveHalves } from '../../state/room';
import { startCamera, startScreen, stopCamera, stopScreen, useTiles } from '../../state/tiles';
import { holdTalk, setPushToTalk, startVoice, stopVoice, useVoice } from '../../state/voice';

import type { Consent } from '../../bindings/Consent';

/** ⛔ Ronin's own consent, which `webview.rs`'s handler is gated on. */
async function consent(yes: boolean): Promise<void> {
  await callBackend('media_consent_set', { yes });
}

/**
 * ⛔⛔ **SCREEN SHARE IS OUT ON macOS, AND THE BUTTON SAYS SO RATHER THAN
 * FAILING** — owner's decision, 2026-09-09.
 *
 * ▶ `objc2-web-kit`'s `WKMediaCaptureType` has no display-capture variant and
 * the Cocoa route is private SPI in a notarised binary. ⚠ A button that threw
 * `NotAllowedError` on one platform would read as a bug on the producer's
 * machine; a named sentence reads as what it is — a limit somebody chose.
 *
 * ⚠ **`userAgent`, not `platform`** — the latter is deprecated and already
 * frozen or absent in some engines, which would make this silently false on the
 * very platform it is about.
 */
function screenShareIsOut(): boolean {
  if (typeof navigator === 'undefined') return false;
  return /Mac OS X|Macintosh/i.test(navigator.userAgent);
}

export function Voice({ peers }: { readonly peers: number }) {
  const { t } = useTranslation();
  const cameraOn = useTiles((state) => state.cameraOn);
  const screenOn = useTiles((state) => state.screenOn);
  const cameraProblem = useTiles((state) => state.cameraProblem);
  const screenProblem = useTiles((state) => state.screenProblem);
  const on = useVoice((state) => state.on);
  const problem = useVoice((state) => state.problem);
  const granted = useVoice((state) => state.granted);
  const pushToTalk = useVoice((state) => state.pushToTalk);
  const talking = useVoice((state) => state.talking);
  const [handled, setHandled] = useState<Consent | null>(null);

  // ⚠ Read after every attempt rather than once: the interesting value —
  // `handlerNeverRan` — only exists *because* something asked.
  useEffect(() => {
    void (async () => {
      const said = await callBackend<Consent>('media_consent');
      if (said !== undefined) setHandled(said);
    })();
  }, [on, problem]);

  const toggle = useCallback(() => {
    void (async () => {
      const halves = liveHalves();
      if (on) await stopVoice(halves, consent);
      else await startVoice(halves, consent);
    })();
  }, [on]);

  // ⛔⛔ **PUSH-TO-TALK IS HELD, SO IT NEEDS BOTH EDGES.** ▶ A `keydown` with no
  // `keyup` leaves a microphone open for the rest of the session, which is the
  // one failure this feature must never have. ⚠ `blur` closes it too: alt-tabbing
  // away with the key down never delivers the `keyup`.
  useEffect(() => {
    if (!pushToTalk || !on) return;
    const down = (event: KeyboardEvent) => {
      if (event.code === 'Backquote' && !event.repeat) void holdTalk(liveHalves(), true);
    };
    const up = (event: KeyboardEvent) => {
      if (event.code === 'Backquote') void holdTalk(liveHalves(), false);
    };
    const gone = () => {
      void holdTalk(liveHalves(), false);
    };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', gone);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', gone);
      // ⛔ And on unmount, so leaving the room does not leave it open.
      void holdTalk(liveHalves(), false);
    };
  }, [pushToTalk, on]);

  const budget = roomBudget(peers);

  return (
    <section className="ronin-voice" data-testid="room-voice">
      <div className="ronin-voice-row">
        <button
          type="button"
          className="ronin-button"
          data-testid="room-mic"
          data-on={String(on)}
          aria-pressed={on}
          onClick={toggle}
        >
          {on ? t('room.micOff') : t('room.micOn')}
        </button>

        {/* ⛔ TASK-110 — the camera. ⚠ Same consent path as the microphone:
            `webview.rs`'s handler is gated on it and denies by default. */}
        <button
          type="button"
          className="ronin-button"
          data-testid="room-camera"
          data-on={String(cameraOn)}
          aria-pressed={cameraOn}
          onClick={() => {
            void (async () => {
              const halves = liveHalves();
              if (cameraOn) await stopCamera(halves, consent);
              else await startCamera(halves, consent);
            })();
          }}
        >
          {cameraOn ? t('room.cameraOff') : t('room.cameraOn')}
        </button>

        {/* ⛔⛔ TASK-111 — the shared screen, or the sentence saying why not.
            ⚠ No consent call: `getDisplayMedia` shows the OS's own picker, and
            choosing a window in it IS the consent. */}
        {screenShareIsOut() ? (
          <span className="ronin-voice-outofreach" data-testid="room-screen-out">
            {t('room.screenNotOnMac')}
          </span>
        ) : (
          <button
            type="button"
            className="ronin-button"
            data-testid="room-screen"
            data-on={String(screenOn)}
            aria-pressed={screenOn}
            onClick={() => {
              void (async () => {
                const halves = liveHalves();
                if (screenOn) await stopScreen(halves);
                else await startScreen(halves);
              })();
            }}
          >
            {screenOn ? t('room.screenOff') : t('room.screenOn')}
          </button>
        )}

        <label className="ronin-voice-ptt">
          <input
            type="checkbox"
            data-testid="room-ptt"
            checked={pushToTalk}
            onChange={(event) => {
              void setPushToTalk(liveHalves(), event.target.checked);
            }}
          />
          {t('room.pushToTalk')}
        </label>
      </div>

      {/* ⚠ Only while it means something, and it says whether it is OPEN rather
          than which key — the key is in the shortcut sheet, where every other
          gesture's name lives. */}
      {on && pushToTalk ? (
        <p className="ronin-voice-talking" data-testid="room-talking" data-live={String(talking)}>
          {talking ? t('room.talking') : t('room.holdToTalk')}
        </p>
      ) : null}

      {/* ⛔ The named cause. Never a spinner, never "something went wrong".
          ⚠ Three separate lines rather than one: a camera that failed and a
          microphone that failed are two different things to fix, and a producer
          reading one message would not know which control it was about. */}
      {problem !== null ? (
        <p className="ronin-voice-problem" data-testid="room-voice-problem">
          {t(`room.voiceProblem.${problem}`)}
        </p>
      ) : null}
      {cameraProblem !== null ? (
        <p className="ronin-voice-problem" data-testid="room-camera-problem">
          {t(`room.voiceProblem.${cameraProblem}`)}
        </p>
      ) : null}
      {screenProblem !== null ? (
        <p className="ronin-voice-problem" data-testid="room-screen-problem">
          {t(`room.voiceProblem.${screenProblem}`)}
        </p>
      ) : null}

      {/* ⛔⛔ What the engine actually gave. ⚠ Drawn only when it is BAD news:
          a producer does not need telling that echo cancellation is on, and a
          green tick beside every session would train them to stop reading it. */}
      {granted !== null && !granted.echoCancellation ? (
        <p className="ronin-voice-warning" data-testid="room-no-aec">
          {t('room.noEchoCancellation')}
        </p>
      ) : null}

      {/* ⛔⛔ What the PERMISSION HANDLER did — the line that stops a bug in
          `webview.rs` being indistinguishable from a producer saying no. */}
      {handled === 'handlerNeverRan' || handled === 'runtimeTooOld' ? (
        <p className="ronin-voice-warning" data-testid="room-consent-broken">
          {t(`room.consent.${handled}`)}
        </p>
      ) : null}

      {/* ⚠ Arithmetic over the peers, not a number in a table — the same rule
          the meters follow. */}
      <p className="ronin-voice-budget" data-testid="room-voice-budget">
        {t('room.voiceBudget', { up: Math.round(budget.up / 1000) })}
      </p>
    </section>
  );
}
