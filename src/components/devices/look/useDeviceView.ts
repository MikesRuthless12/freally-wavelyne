/**
 * ⛔ **A device's picture, asked of the device** — TASK-679C: the look's rule is that the picture
 * is the engine's own answer, so a face or a card asks for it by command and draws what comes back.
 *
 * - `time_view`: an audio effect built with the producer's controls and sent one hit
 *   (`wavelyne_app::lookview`);
 * - `note_view`: an instrument built as the rack builds it and played its own note
 *   (`wavelyne_app::noteview`);
 * - `shape_view`: the picture an effect declares, measured — the curve it applies over
 *   frequency, what it does to a signal, its levels (`wavelyne_app::shapeview`);
 * - `phrase_view`: a note device built with the producer's controls and played one phrase, and
 *   the notes it sends on (`wavelyne_app::phraseview`, TASK-679L).
 *
 * ⚠ Asked again when a control moves — one question in flight, the newest settings asked next —
 * so a turning knob redraws as fast as the device answers and no faster. Nothing until it
 * answers, and with no engine: the picture then draws nothing.
 *
 * ⛔ One hook for every picture command: the asking, the one-in-flight rule and the unmount guard
 * are written once.
 */

import { useEffect, useRef, useState } from 'react';

import type { DeviceShapeView } from '../../../bindings/DeviceShapeView';
import type { NoteView } from '../../../bindings/NoteView';
import type { PhraseView } from '../../../bindings/PhraseView';
import type { TimeView } from '../../../bindings/TimeView';
import { callBackend } from '../../../lib/backend';

/** What each picture command answers. */
interface PictureAnswers {
  time_view: TimeView;
  note_view: NoteView;
  shape_view: DeviceShapeView;
  phrase_view: PhraseView;
}

/**
 * ⛔ **What a picture command has said so far** — `answered` false until the engine answers;
 * then `view`, or `null` where the engine has no such picture for this device (a hosted plugin,
 * a device this build does not make). ⚠ The two are told apart: *not answered yet* is the
 * screen's waiting line, *answered: none* is no picture at all.
 */
export interface DeviceAnswer<View> {
  readonly answered: boolean;
  readonly view: View | null;
}

/**
 * ⛔ **One picture command's answer for `device` on `track`**, asked again as `revision` moves.
 * ⚠ With `track` undefined nothing is asked — how a picture that is not needed yet (a device's
 * hit, while its declared picture has not said whether it has anything to draw) costs nothing.
 */
export function useDeviceAnswer<Command extends keyof PictureAnswers>(
  command: Command,
  track: string | undefined,
  device: string,
  revision: string,
): DeviceAnswer<PictureAnswers[Command]> {
  type Answer = PictureAnswers[Command];
  const [answer, setAnswer] = useState<DeviceAnswer<Answer>>({ answered: false, view: null });
  const asked = useRef({ command, track, device });
  const flight = useRef({ asking: false, again: false, live: true });
  useEffect(() => {
    asked.current = { command, track, device };
  });
  useEffect(() => {
    const state = flight.current;
    state.live = true;
    return () => {
      state.live = false;
    };
  }, []);
  useEffect(() => {
    const state = flight.current;
    const ask = (): void => {
      const { command: which, track: on, device: of } = asked.current;
      if (on === undefined) return;
      if (state.asking) {
        state.again = true;
        return;
      }
      state.asking = true;
      void callBackend<Answer | null>(which, { track: on, device: of }).then((said) => {
        state.asking = false;
        if (!state.live) return;
        if (said !== undefined) setAnswer({ answered: true, view: said });
        if (state.again) {
          state.again = false;
          ask();
        }
      });
    };
    ask();
  }, [command, track, device, revision]);
  return answer;
}

/** One picture command's view, or `null` until it answers (and where it answers none). */
export function useDeviceView<Command extends keyof PictureAnswers>(
  command: Command,
  track: string | undefined,
  device: string,
  revision: string,
): PictureAnswers[Command] | null {
  return useDeviceAnswer(command, track, device, revision).view;
}

/** An audio effect's picture: its own answer to one hit. */
export function useTimeView(
  track: string | undefined,
  device: string,
  revision: string,
): TimeView | null {
  return useDeviceView('time_view', track, device, revision);
}

/** An instrument's picture: the note it plays, as it sounds now. */
export function useNoteView(
  track: string | undefined,
  device: string,
  revision: string,
): NoteView | null {
  return useDeviceView('note_view', track, device, revision);
}
