/**
 * ⛔⛔ **WHAT THIS MACHINE IS SENDING, AND EVERYTHING A PRODUCER CAN SEE ABOUT
 * IT** — TASK-109, TASK-110, TASK-111.
 *
 * ▶ `prd.md` § 2.5: ~32 kbps mono Opus, transparent for speech. ⛔ **Voice is
 * never the thing the app disables to save bandwidth**, and nothing here implies
 * it should be — there is no quality selector and no *"reduce voice"*.
 *
 * # ⛔⛔ EVERY LINE BELOW EXISTS BECAUSE ITS ABSENCE WOULD BE SILENT
 *
 * | **The buttons** | the affordances. Nothing else opens a device. |
 * | ⛔ **The named failure** | `getUserMedia` fails six distinguishable ways and *"could not start voice"* sends a producer nowhere. Same rule as FR-C09's diagnosis. |
 * | ⛔⛔ **What the engine GRANTED** | the only honest evidence about echo cancellation this product has — the canceller is inside the webview where no test can reach it. |
 * | ⛔⛔ **What the permission handler DID** | measured on 2026-09-10: before `webview.rs` existed, `getUserMedia` in the shipped binary **hung for ever with no dialog and no error**. |
 * | ⛔⛔ **Whether VP8 is actually pinned** | `setCodecPreferences` is the only enforceable form of *"H.264 is out"*. If it did not take, the rule is not being enforced and saying nothing would imply it was. |
 * | ⚠ **The level** | the one control whose state a producer must never misread is an open microphone. |
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../lib/backend';
import { mediaGap } from '../../lib/room/media';
import { OPEN_DB } from '../../lib/room/gate';
import { roomBudget } from '../../lib/room/voice';
import { IS_APPLE, isTyping } from '../../lib/shortcuts';
import {
  gateIsOpen,
  holdTalk,
  micLevel,
  setNoiseGate,
  setPushToTalk,
  startCapture,
  stopCapture,
  useCapture,
} from '../../state/capture';

import type { Consent } from '../../bindings/Consent';
import { Toggle } from '../controls/Toggle';
import { IconToggle } from '../kit/IconButton';
import { Group } from '../kit/Panel';
import { requestFrame } from '../../lib/frameClock';

/** ⛔ The floor the meter draws from. Quieter than this is "nothing". */
const FLOOR_DB = -60;

/**
 * ⚠ **Polled on an animation frame, not pushed from a timer.**
 *
 * ⛔ The first draft wrote the level into the store ten times a second, which
 * re-ran every selector in this component and in the roster to move one bar. ▶ A
 * meter is the one thing in an interface that should read rather than subscribe.
 */
function MicLevel() {
  const bar = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    let running = true;
    const draw = () => {
      if (!running) return;
      const element = bar.current;
      if (element !== null) {
        const level = micLevel();
        const filled = Math.max(0, Math.min(1, (level - FLOOR_DB) / (0 - FLOOR_DB)));
        element.style.width = `${filled * 100}%`;
        element.dataset['open'] = String(gateIsOpen());
      }
      requestFrame(draw);
    };
    requestFrame(draw);
    return () => {
      running = false;
    };
  }, []);

  return (
    <div className="wavelyne-mic-level" data-testid="room-mic-level">
      <div ref={bar} className="wavelyne-mic-level-bar" />
    </div>
  );
}

export function Voice({ peers }: { readonly peers: number }) {
  const { t } = useTranslation();
  const on = useCapture((state) => state.on);
  const problem = useCapture((state) => state.problem);
  const granted = useCapture((state) => state.granted);
  const noiseGate = useCapture((state) => state.noiseGate);
  const pushToTalk = useCapture((state) => state.pushToTalk);
  const talking = useCapture((state) => state.talking);
  const vp8 = useCapture((state) => state.vp8);
  const [handled, setHandled] = useState<Consent | null>(null);

  // ⚠ Read after every attempt rather than once: the interesting values —
  // `handlerNeverRan`, `runtimeTooOld` — only exist *because* something asked.
  useEffect(() => {
    void (async () => {
      const said = await callBackend<Consent>('media_consent');
      if (said !== undefined) setHandled(said);
    })();
  }, [on, problem]);

  const toggle = useCallback((slot: 'voice' | 'camera' | 'screen', isOn: boolean) => {
    void (isOn ? stopCapture(slot) : startCapture(slot));
  }, []);

  // ⛔⛔ **PUSH-TO-TALK IS HELD, SO IT NEEDS BOTH EDGES.** ▶ A `keydown` with no
  // `keyup` leaves a microphone open for the rest of the session, which is the
  // one failure this feature must never have. ⚠ `blur` closes it too:
  // alt-tabbing away with the key down never delivers the `keyup`.
  useEffect(() => {
    if (!pushToTalk || !on.voice) return;
    const down = (event: KeyboardEvent) => {
      // ⛔⛔ **NOT WHILE SOMEBODY IS TYPING — a privacy rule, not a nicety.** ▶ The
      // backtick is a character: typed into the chat box, a lyric line or a
      // track name it opened the microphone to the whole room. `isTyping` is the
      // same test every shortcut already passes through.
      if (isTyping(event.target)) return;
      if (event.code === 'Backquote' && !event.repeat) void holdTalk(true);
    };
    const up = (event: KeyboardEvent) => {
      // ⛔ **No typing guard on the way UP.** A key held outside a field and let
      // go inside one must still close the microphone.
      if (event.code === 'Backquote') void holdTalk(false);
    };
    const gone = () => {
      void holdTalk(false);
    };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', gone);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', gone);
      // ⛔ And on unmount, so leaving the room does not leave it open.
      void holdTalk(false);
    };
  }, [pushToTalk, on.voice]);

  // ⛔ What this webview cannot do at all, said once and above everything —
  // a camera button over a build with no `mediaDevices` is a button that can
  // only fail. See `lib/room/media.ts` for why the order matters.
  const gap = mediaGap();

  return (
    <section className="wavelyne-voice" data-testid="room-voice">
      {gap !== null ? (
        <p className="wavelyne-voice-problem" data-testid="room-media-gap">
          {t(`room.mediaGap.${gap}`)}
        </p>
      ) : null}

      {/*
        ⛔⛔ **ON OR OFF, SO ICON TOGGLES** — TASK-437I (the owner, 2026-11-04: *"not
        just a bunch of buttons"*). ⚠ Each is named for what it turns on and wears
        `aria-pressed` and the LED pip, so its state is said and drawn — the
        microphone above all, the one control in this product whose state a
        producer must never misread.
      */}
      <div className="wavelyne-voice-row">
        <Group label={t('room.layout.media')}>
          <IconToggle
            glyph="mic"
            label={t('room.micOn')}
            on={on.voice}
            testId="room-mic"
            onChange={() => {
              toggle('voice', on.voice);
            }}
          />

          <IconToggle
            glyph="camera"
            label={t('room.cameraOn')}
            on={on.camera}
            testId="room-camera"
            onChange={() => {
              toggle('camera', on.camera);
            }}
          />

          {/* ⛔⛔ TASK-111 — the shared screen, or the sentence saying why not.
              ▶ macOS is out by the owner's decision of 2026-09-09: WKWebView has
              no display-capture variant and the Cocoa route is private SPI in a
              notarised binary. ⚠ A button that threw would read as a bug on the
              producer's machine instead of a limit somebody chose. */}
          {IS_APPLE ? null : (
            <IconToggle
              glyph="screen"
              label={t('room.screenOn')}
              on={on.screen}
              testId="room-screen"
              onChange={() => {
                toggle('screen', on.screen);
              }}
            />
          )}
        </Group>
        {IS_APPLE ? (
          <span className="wavelyne-voice-outofreach" data-testid="room-screen-out">
            {t('room.screenNotOnMac')}
          </span>
        ) : null}
      </div>

      {/* ⚠ Only while the microphone is open — a meter over a shut one is a
          decoration that reads as a fault. */}
      {on.voice ? <MicLevel /> : null}

      {/* ⛔ Push-to-talk and the noise gate are on or off, so they are the
          rendered switch (owner, 2026-10-06: Freally Flipcopy's on/off toggles
          all across the app), not two lone checkboxes. */}
      <div className="wavelyne-voice-row">
        <Toggle
          label={t('room.pushToTalk')}
          checked={pushToTalk}
          testId="room-ptt"
          onChange={(on) => {
            void setPushToTalk(on);
          }}
        />

        {/* ⛔⛔ **THE CONTROL THAT MAKES THE NOISE GATE REACHABLE AT ALL.** ⚠ It
            ships OFF: whether a WebAudio graph between the microphone and the
            sender defeats the engine's own echo canceller is UNPROVEN, and can
            only be answered by listening. A producer turns it on knowingly. */}
        <Toggle
          label={t('room.noiseGate')}
          checked={noiseGate}
          testId="room-noise-gate"
          onChange={(on) => {
            void setNoiseGate(on);
          }}
        />
      </div>

      {on.voice && noiseGate ? (
        <p className="wavelyne-voice-talking">{t('room.noiseGateWhy', { at: OPEN_DB })}</p>
      ) : null}

      {on.voice && pushToTalk ? (
        <p
          className="wavelyne-voice-talking"
          data-testid="room-talking"
          data-live={String(talking)}
        >
          {talking ? t('room.talking') : t('room.holdToTalk')}
        </p>
      ) : null}

      {/* ⛔ The named cause, per slot. Three lines rather than one: a camera that
          failed and a microphone that failed are two different things to fix.
          ⛔⛔ **And three SENTENCES, not one sentence three times.** Every slot
          drew `room.voiceProblem`, so a camera another program held read "another
          program is holding the MICROPHONE" — sending a producer to close the
          wrong thing. */}
      {(['voice', 'camera', 'screen'] as const).map((slot) => {
        const cause = problem[slot];
        if (cause === null) return null;
        return (
          <p key={slot} className="wavelyne-voice-problem" data-testid={`room-${slot}-problem`}>
            {slot === 'voice'
              ? t(`room.voiceProblem.${cause}`)
              : slot === 'camera'
                ? t(`room.cameraProblem.${cause}`)
                : t(`room.screenProblem.${cause}`)}
          </p>
        );
      })}

      {/* ⛔⛔ Drawn only when it is BAD news. A green tick beside every session
          would train a producer to stop reading these lines, which costs exactly
          the case they exist for. */}
      {granted !== null && !granted.echoCancellation ? (
        <p className="wavelyne-voice-warning" data-testid="room-no-aec">
          {t('room.noEchoCancellation')}
        </p>
      ) : null}

      {!vp8 ? (
        <p className="wavelyne-voice-warning" data-testid="room-no-vp8">
          {t('room.noVp8')}
        </p>
      ) : null}

      {handled === 'handlerNeverRan' || handled === 'runtimeTooOld' ? (
        <p className="wavelyne-voice-warning" data-testid="room-consent-broken">
          {t(`room.consent.${handled}`)}
        </p>
      ) : null}

      {/* ⚠ Arithmetic over the peers, not a number in a table. */}
      <p className="wavelyne-voice-budget" data-testid="room-voice-budget">
        {t('room.voiceBudget', { up: Math.round(roomBudget(peers) / 1000) })}
      </p>
    </section>
  );
}
