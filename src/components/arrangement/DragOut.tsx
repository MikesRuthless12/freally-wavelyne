/**
 * ⛔⛔ **THE HANDLES A TRACK LEAVES THE WINDOW BY** — TASK-367.
 *
 * A handle on every track's header, and one in the toolbar for the whole
 * arrangement beside the MIDI-or-audio choice. Press one and drag it to the
 * desktop or into another program: the track lands there as files — a `.mid`
 * per part or audio with the mix kept, and while Ctrl (Command on a Mac) is
 * held, one file holding them all. The gesture itself is
 * `state/dragout.ts`'s; this file is the handles and what they show.
 *
 * ⛔ **A click picks; a drag drags.** A click on a track's handle picks the
 * track (the handle lights Freally green, the toggles' rule); dragging any
 * picked handle takes every picked track, and dragging one that is not picked
 * takes that track alone. That is how several tracks go together without a
 * second selection model beside the mixer's one selected strip.
 *
 * ⚠ **Drawn only where Rust says there is a drag source** (`drag_supported`).
 * A handle that looks draggable and drops nothing is worse than none.
 */

import { useRef, type PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import {
  THRESHOLD_PX,
  abandonDrag,
  beginDrag,
  dismissDragProblem,
  setDragFormat,
  subjectFor,
  togglePicked,
  useDragOut,
  type DragFormat,
  type DragSubject,
  type Gesture,
  type Told,
} from '../../state/dragout';
import { useArrangement } from '../../state/seam';

import { drawDragPreview } from './dragPreview';
import { percentOf } from './layout';
import { DismissButton } from './StatusBar';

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
 * `subjectOf` is asked at the press, `labelOf` at the threshold, and `onClick`
 * only when the press never travelled.
 */
function useDragGesture(
  subjectOf: () => DragSubject,
  labelOf: (subject: DragSubject) => string,
  tracksOf: () => readonly ArrangementTrack[],
  onClick?: () => void,
) {
  const { t } = useTranslation();
  const format = useDragOut((state) => state.format);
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
      live.preview = drawDragPreview(labelOf(what), files, format);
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

/** ⚠ The arrangement's tracks now, read at the press — not subscribed to. */
const arrangementTracks = (): readonly ArrangementTrack[] =>
  useArrangement.getState().view?.tracks ?? [];

/**
 * ⛔ **A track's handle**, in its header.
 *
 * ⚠ The arrangement's tracks are read from the store at the press, never
 * subscribed to, so two hundred headers do not re-render on every edit for a
 * handle nobody is touching.
 */
export function TrackDragHandle({ track }: { track: ArrangementTrack }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const picked = useDragOut((state) => state.picked.includes(track.id));
  const handlers = useDragGesture(
    () =>
      subjectFor(
        track.id,
        arrangementTracks().map((each) => each.id),
      ),
    // ⚠ The track's own name alone, and how many when it carries others.
    (subject) =>
      !subject.whole && subject.tracks.length > 1
        ? t('dragout.previewTracks', { tracks: subject.tracks.length })
        : track.name,
    arrangementTracks,
    () => {
      togglePicked(track.id);
    },
  );
  if (!supported) return null;
  return (
    <button
      type="button"
      className="wavelyne-strip-button"
      data-role="drag"
      // ⛔ A toggle: picked or not. Gray off, white under the pointer, Freally
      // green on — the strip button's own rule (`toggles.test.ts`).
      aria-pressed={picked}
      aria-label={t('dragout.handle', { track: track.name })}
      title={t('dragout.handle', { track: track.name })}
      data-hint={t('dragout.hint')}
      data-testid={`drag-handle-${track.id}`}
      // ⚠ Grab is a cursor that means something, so it stays the system's
      // (the fleet cursor gives way to it).
      style={{ cursor: 'grab' }}
      {...handlers}
    >
      ⇗
    </button>
  );
}

/**
 * ⛔ **The toolbar's half**: MIDI or audio, the whole arrangement's handle, and
 * what a drag is doing — "getting it ready" while a long render runs under a
 * held button, and what Rust refused when it did.
 */
export function DragOutBar({ tracks }: { tracks: readonly ArrangementTrack[] }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const format = useDragOut((state) => state.format);
  const phase = useDragOut((state) => state.phase);
  const progress = useDragOut((state) => state.progress);
  const problem = useDragOut((state) => state.problem);
  const stalled = useDragOut((state) => state.stalled);
  const handlers = useDragGesture(
    () => ({ whole: true }),
    () => t('dragout.previewWhole'),
    () => tracks,
  );
  if (!supported) return null;

  const choice = (option: DragFormat, label: string) => (
    <button
      type="button"
      className="wavelyne-strip-button"
      data-role="drag-format"
      // ⛔ The toggles' rule: the chosen one is lit Freally green.
      aria-pressed={format === option}
      title={label}
      data-hint={t('dragout.formatHint')}
      data-testid={`drag-format-${option}`}
      onClick={() => {
        setDragFormat(option);
      }}
    >
      {label}
    </button>
  );

  return (
    <>
      <div className="wavelyne-arr-tools" role="group" aria-label={t('dragout.format')}>
        {/* ⚠ `mixer.kind.*`: the same two words the headers and the mixer
            already show for the same two kinds. */}
        {choice('midi', t('mixer.kind.midi'))}
        {choice('audio', t('mixer.kind.audio'))}
        <button
          type="button"
          className="wavelyne-strip-button"
          data-role="drag"
          aria-label={t('dragout.whole')}
          title={t('dragout.whole')}
          data-hint={t('dragout.wholeHint')}
          data-testid="drag-arrangement"
          style={{ cursor: 'grab' }}
          {...handlers}
        >
          ⇗
        </button>
      </div>
      {phase === 'preparing' && (
        // ⛔ A whole arrangement as audio is seconds of rendering under a held
        // button; without a number it reads as the application having hung.
        <span className="wavelyne-convert-note" role="status" data-testid="drag-preparing">
          {progress > 0
            ? t('dragout.preparingPercent', { percent: percentOf(progress) })
            : t('dragout.preparing')}
        </span>
      )}
      {phase === 'failed' && (problem !== null || stalled) && (
        <span className="wavelyne-convert-note" role="status" data-testid="drag-problem">
          {problem ?? t('dragout.stalled')}
          <DismissButton onClick={dismissDragProblem} />
        </span>
      )}
    </>
  );
}
