/**
 * ⛔⛔ **THE DRAG-OUT GESTURE: ONE PRESS, FROM `pointerdown` TO ITS END** — TASK-367,
 * and Phase M4's TASK-393 (the Sheets tray's grips).
 *
 * Every handle a track leaves the window by — the arrangement's (`DragOut.tsx`)
 * and the Sheets tray's (`sheets/Grip.tsx`) — presses through this one hook:
 * a click picks, a drag past the threshold draws the picture, tells the shell
 * what Ctrl chooses between, and starts `state/dragout.ts`' `beginDrag`.
 * ⛔ **One gesture, never a copy**: the review fixes it carries (C-2, C-3, B-4)
 * and the way it counts files are every handle's.
 *
 * ⚠ A module of its own (no component in it), so the handles' files export only
 * components (`react-refresh/only-export-components`).
 */

import { useRef, type PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import {
  THRESHOLD_PX,
  abandonDrag,
  beginDrag,
  useDragOut,
  type DragFormat,
  type DragSubject,
  type Gesture,
  type Told,
} from '../../state/dragout';

import { drawDragPreview } from './dragPreview';

/**
 * ⚠ **How many files a drag of `subject` lands as with no modifier** — for the
 * picture's marks and the shell's sentence. Counted the way Rust picks: a
 * part with notes for MIDI, a track with something on it for audio, and the
 * whole arrangement's playing parts (never a group, whose sound its parts
 * already carry).
 */
function filesOf(
  subject: DragSubject,
  format: DragFormat,
  tracks: readonly ArrangementTrack[],
): number {
  const picked = subject.whole
    ? tracks.filter((track) => track.kind === 'audio' || track.kind === 'midi')
    : tracks.filter((track) => subject.tracks.includes(track.id));
  const sounding = picked.filter(
    (track) => track.clipCount > 0 || (!subject.whole && track.kind === 'group'),
  );
  return format === 'midi'
    ? sounding.filter((track) => track.kind === 'midi').length
    : sounding.length;
}

/** What the shell says beside the picture, with no modifier and with Ctrl. */
function toldFor(t: TFunction, format: DragFormat, files: number): Told {
  return format === 'midi'
    ? { plain: t('dragout.tellMidiPlain', { files }), stacked: t('dragout.tellMidiStacked') }
    : { plain: t('dragout.tellAudioPlain', { files }), stacked: t('dragout.tellAudioStacked') };
}

/**
 * ⛔ **One press, from `pointerdown` to its end** — MIDI Master's chip gesture.
 *
 * `subjectOf` is asked at the press, `labelOf` at the threshold (with the
 * files the drop lands as), and `onClick` only when the press never travelled.
 * ⚠ `pinned` drags as that format whatever the toolbar's choice — the Sheets
 * tray's grips (`sheets/Grip.tsx`), which are always MIDI.
 */
export function useDragGesture(
  subjectOf: () => DragSubject,
  labelOf: (subject: DragSubject, files: number) => string,
  tracksOf: () => readonly ArrangementTrack[],
  onClick?: () => void,
  pinned?: DragFormat,
) {
  const { t } = useTranslation();
  const chosen = useDragOut((state) => state.format);
  const format = pinned ?? chosen;
  // ⛔ This handle's own gesture: two handles must never share one.
  const gesture = useRef<Gesture | null>(null);
  const subject = useRef<DragSubject | null>(null);
  const from = useRef<{ x: number; y: number } | null>(null);
  // ⛔ Set when the gesture became a drag, read by the click that follows it:
  // the pointer is captured, so a drag released anywhere still clicks here.
  const dragged = useRef(false);

  const end = (): void => {
    dragged.current = gesture.current?.moved ?? false;
    if (gesture.current !== null) gesture.current.held = false;
    gesture.current = null;
    subject.current = null;
    from.current = null;
    abandonDrag();
  };

  return {
    onClick: () => {
      if (dragged.current) {
        dragged.current = false;
        return;
      }
      onClick?.();
    },
    onPointerDown: (event: ReactPointerEvent<HTMLButtonElement>) => {
      if (event.button !== 0) return;
      // ⚠ **The header's own press still happens**, as it does under M, S, R
      // and I: it selects the strip. Its regrouping drag does not, because
      // `startPointerDrag` never starts from a button — a handle picks the
      // track up and out, never into a group.
      //
      // ⛔⛔ **Captured, or the drag never leaves the handle.** A mouse
      // pointer is not captured implicitly, so past the button's edge it stops
      // sending moves and the release — and the gesture never crosses the
      // threshold. The capture is the webview's DOM capture; Rust releases the
      // operating system's before it enters the drag loop.
      event.currentTarget.setPointerCapture(event.pointerId);
      from.current = { x: event.clientX, y: event.clientY };
      subject.current = subjectOf();
      gesture.current = { held: true, moved: false, preview: null, told: null };
    },
    onPointerMove: (event: ReactPointerEvent<HTMLButtonElement>) => {
      const start = from.current;
      const live = gesture.current;
      const what = subject.current;
      if (start === null || live === null || what === null || live.moved) return;
      const far =
        Math.abs(event.clientX - start.x) > THRESHOLD_PX ||
        Math.abs(event.clientY - start.y) > THRESHOLD_PX;
      if (!far) return;
      // ⚠ **Drawn here, once, not on the press**: the threshold is the first
      // moment the press is known to be a drag, and an ordinary click never
      // pays for a picture.
      const files = filesOf(what, format, tracksOf());
      live.preview = drawDragPreview(labelOf(what, files), files, format);
      // ⚠ Only where Ctrl has something to choose between.
      live.told = files > 1 ? toldFor(t, format, files) : null;
      live.moved = true;
      // ⛔⛔ **And only now is anything prepared** (review, 2026-10-30: C-2,
      // C-3, B-4). The press used to start `drag_prepare`, so a click that
      // only picked the track rendered it: in Audio mode every hosted
      // plugin's state was captured and an export sandbox started for each,
      // and on a track with nothing to drag Rust's refusal stayed on the bar
      // as if a drag had failed. ⚠ The render now starts at the threshold,
      // and the OS drag waits for it while the button is held.
      void beginDrag(what, format, live);
    },
    onPointerUp: end,
    onPointerCancel: end,
  };
}
